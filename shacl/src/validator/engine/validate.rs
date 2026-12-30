use crate::error::ValidationError;
use crate::ir::{IRNodeExpr, IRSchema, IRShape, ReifierInfo, node_expr_is_true};
use crate::node_functions::Scope;
use crate::types::MessageMap;
use crate::validator::engine::Engine;
use crate::validator::engine::focus_nodes_ops::FocusNodesOps;
use crate::validator::engine::value_nodes_ops::ValueNodesOps;
use crate::validator::nodes::{FocusNodes, ValueNodes};
use crate::validator::recursion::cut_outcome;
use crate::validator::report::{Evidence, ValidationOutcome, ValidationResult};
use crate::validator::subgraph::SubgraphTracker;
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{NeighsRDF, Rdf, SHACLPath};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

/// Validate RDF data using SHACL
pub trait Validate<RDF: Rdf> {
    fn validate(
        &self,
        store: &RDF,
        runner: &mut dyn Engine<RDF>,
        targets: Option<&FocusNodes<RDF>>,
        source_shape: Option<&IRShape>, // TODO - Review if this is needed since its probably the same as self
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError>;
}

impl<RDF: NeighsRDF + Debug> Validate<RDF> for IRShape {
    fn validate(
        &self,
        store: &RDF,
        runner: &mut dyn Engine<RDF>,
        targets: Option<&FocusNodes<RDF>>,
        source_shape: Option<&IRShape>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        match runner.subgraph_tracker().cloned() {
            Some(tracker) => self.validate_tracked(store, runner, targets, source_shape, shapes_graph, &tracker),
            None => self.validate_untracked(store, runner, targets, source_shape, shapes_graph),
        }
    }
}

impl IRShape {
    fn validate_untracked<RDF: NeighsRDF + Debug>(
        &self,
        store: &RDF,
        runner: &mut dyn Engine<RDF>,
        targets: Option<&FocusNodes<RDF>>,
        source_shape: Option<&IRShape>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        crate::with_stack(|| {
            let mut entered_chain = Vec::new();
            let outcome = self.validate_shape(store, runner, targets, source_shape, shapes_graph, &mut entered_chain);
            // These nodes are no longer "in progress", even after an error
            if let Some(idx) = shapes_graph.get_idx(self.id()) {
                for obj in entered_chain {
                    runner.chain_exit(&obj, *idx);
                }
            }
            outcome
        })
    }

    /// Validates the focus nodes one by one, telling `tracker` which
    /// `(focus node, shape)` pair each read belongs to and whether it
    /// conforms (see [`crate::validator::subgraph`]). Validating them in one
    /// batch would mix the reads of all of them.
    fn validate_tracked<RDF: NeighsRDF + Debug>(
        &self,
        store: &RDF,
        runner: &mut dyn Engine<RDF>,
        targets: Option<&FocusNodes<RDF>>,
        source_shape: Option<&IRShape>,
        shapes_graph: &IRSchema,
        tracker: &SubgraphTracker,
    ) -> Result<ValidationOutcome, ValidationError> {
        // A shape with no index is not cached: its reads belong to the pair that uses it
        let Some(idx) = shapes_graph.get_idx(self.id()).copied() else {
            return self.validate_untracked(store, runner, targets, source_shape, shapes_graph);
        };
        let selected;
        let focus_nodes = if let Some(targets) = targets {
            targets
        } else {
            let at_top_level = tracker.at_top_level();
            if at_top_level {
                tracker.begin_targets(idx);
            }
            let nodes = self.focus_nodes(store, runner, shapes_graph);
            if at_top_level {
                tracker.end_targets();
            }
            selected = nodes?;
            &selected
        };
        let mut outcome = ValidationOutcome::new();
        for node in focus_nodes.iter() {
            let Ok(object) = RDF::term_as_object(node) else {
                outcome.extend(self.validate_untracked(
                    store,
                    runner,
                    Some(&FocusNodes::single(node.clone())),
                    source_shape,
                    shapes_graph,
                )?);
                continue;
            };
            tracker.enter((object, idx));
            let node_outcome = self.validate_untracked(
                store,
                runner,
                Some(&FocusNodes::single(node.clone())),
                source_shape,
                shapes_graph,
            );
            match node_outcome {
                Ok(node_outcome) => {
                    tracker.exit(node_outcome.conforms());
                    outcome.extend(node_outcome);
                },
                Err(e) => {
                    tracker.reset_stack();
                    return Err(e);
                },
            }
        }
        Ok(outcome)
    }

    fn validate_shape<RDF: NeighsRDF + Debug>(
        &self,
        store: &RDF,
        runner: &mut dyn Engine<RDF>,
        targets: Option<&FocusNodes<RDF>>,
        source_shape: Option<&IRShape>,
        shapes_graph: &IRSchema,
        entered_chain: &mut Vec<Object>,
    ) -> Result<ValidationOutcome, ValidationError> {
        // Get focus nodes
        let focus_nodes = match targets {
            None => &self.focus_nodes(store, runner, shapes_graph)?,
            Some(targets) => targets,
        };

        // Skips validation if the shape is deactivated.
        let focus_nodes = &get_active_focus_nodes(self, store, runner, focus_nodes, shapes_graph)?;
        let focus_nodes = &nodes_that_meet_conditions(self, store, runner, focus_nodes, shapes_graph)?;
        if focus_nodes.is_empty() {
            return Ok(ValidationOutcome::new());
        }

        // Resolve the ShapeLabelIdx for the current shape (used for memoization)
        let idx = shapes_graph.get_idx(self.id());

        // Check the cache: filter out focus nodes that have already been validated
        // and collect their cached outcome. Focus nodes that are already being
        // validated further up this engine's own call stack (a recursive shape
        // reference) are cut with the default outcome for the configured
        // recursion semantics instead of recursing forever — see
        // `crate::validator::recursion`.
        let mut cached_outcome = ValidationOutcome::new();
        // The results, details and evidences that this call holds, as max_results counts them
        let mut held = 0;
        // Multi-node calls only ever occur for a *batch* of independent
        // targets (this shape's own top-level targets, or the nodes of a
        // node expression) — siblings, not ancestors of each other. Only a
        // single-node call represents one specific node's own place on the
        // recursive-descent path, so only those are chain-eligible: a
        // sibling batch must never poison another sibling by making it look
        // like an ancestor just because they're being resolved together.
        // Every *nested* recursive call in this crate targets exactly one
        // node (`FocusNodes::single`), so this doesn't weaken cycle
        // detection — it just avoids false positives at the batch root.
        let single_node_call = focus_nodes.len() == 1;
        let uncached_focus_nodes = if let Some(idx) = idx {
            let mut uncached = Vec::new();
            for fnode in focus_nodes.iter() {
                let node_object = RDF::term_as_object(fnode);
                let Ok(obj) = node_object else {
                    uncached.push(fnode.clone());
                    continue;
                };
                if let Some(outcome) = runner.get_cached_outcome(&obj, *idx) {
                    check_max_results(self, &mut held, &outcome, runner)?;
                    cached_outcome.extend(outcome);
                    continue;
                }
                if runner.is_in_chain(&obj, *idx) {
                    cached_outcome.extend(kept(cut_outcome(runner.recursion_semantics(), self, &obj), runner));
                    continue;
                }
                if single_node_call {
                    runner.chain_enter(obj.clone(), *idx);
                    entered_chain.push(obj);
                }
                uncached.push(fnode.clone());
            }
            FocusNodes::from_iter(uncached)
        } else {
            focus_nodes.clone()
        };

        // If all focus nodes were cached (or cut as recursive references), return early
        if uncached_focus_nodes.is_empty() {
            return Ok(cached_outcome);
        }

        // ValueNodes = set of nodes that are going to be used during validation
        // This set of nodes is obtained from the set of (uncached) focus nodes
        let value_nodes = self.value_nodes(store, &uncached_focus_nodes, runner, shapes_graph)?;

        let components = self.components();

        // 3. Check each of the components
        let mut component_outcome = ValidationOutcome::new();
        for (position, component) in components.iter().enumerate() {
            let active = active_value_nodes(self, position, store, runner, &value_nodes, shapes_graph)?;
            let outcome = runner.evaluate(
                store,
                self,
                component,
                active.as_ref().unwrap_or(&value_nodes),
                source_shape,
                self.path(),
                shapes_graph,
            )?;
            let outcome = annotated_outcome(self, position, store, runner, &value_nodes, outcome, shapes_graph)?;
            let outcome = kept(outcome, runner);
            check_max_results(self, &mut held, &outcome, runner)?;
            component_outcome.extend(outcome);
        }

        if let Some(reifier_info) = self.reifier_info() {
            let outcome = validate_reifiers(self, store, runner, reifier_info, &uncached_focus_nodes, shapes_graph)?;
            let outcome = kept(outcome, runner);
            check_max_results(self, &mut held, &outcome, runner)?;
            component_outcome.extend(outcome);
        }

        // After validating the constraints of the current shape, validate any nested
        // property shapes.
        //
        // Per the SHACL spec, each value node of the current shape becomes a focus node
        // for the nested property shapes:
        //   - For a NodeShape: value_nodes[F] = {F}, so nested targets == focus nodes.
        //   - For a PropertyShape (path P): value_nodes[F] = objects(F, P), so nested
        //     targets are the nodes reachable via P — NOT the original focus nodes.
        //
        // We iterate per-focus-node (not with a flattened unique set) so that multiplicity
        // is preserved: if the same value node is reached from N different focus nodes,
        // the nested property shape is invoked N times. The shared cache ensures each
        // unique (value-node, shape) pair is only truly validated once; subsequent
        // invocations for the same pair return the cached outcome, correctly producing
        // one violation entry per path that led to the offending node.
        //
        // The violations of a nested property shape are about the value nodes, not about the
        // focus node of this shape. So the outcome returned by `shape.validate` can't be safely re-bucketed below
        // by matching each violation's own `focus_node()` against `orig` — instead we
        // attribute the *entire* returned outcome to `orig`, since that's exactly the
        // node this loop iteration validated on this shape's behalf.
        let mut nested_by_focus: HashMap<Object, ValidationOutcome> = HashMap::new();
        for (position, ps) in self.property_shapes().iter().enumerate() {
            let shape = shapes_graph.get_shape_from_idx_e(ps)?;
            let active = match self.annotations().of_property_shape(position) {
                // The positions of the property shapes follow the ones of the components
                Some(off) => {
                    let position = Some((components.len() + position, 0));
                    let nodes = uncached_focus_nodes.clone();
                    Some(active_nodes(self, position, off, store, runner, &nodes, shapes_graph)?)
                },
                None => None,
            };
            for (orig, vn) in value_nodes.iter() {
                if active.as_ref().is_some_and(|active| !active.contains(orig)) {
                    continue;
                }
                let outcome = nested_by_focus.entry(RDF::term_as_object(orig)?).or_default();
                // One call per value node, so that each one joins the recursion chain
                for node in vn.iter() {
                    let node = FocusNodes::single(node.clone());
                    let nested = shape.validate(store, runner, Some(&node), Some(self), shapes_graph)?;
                    // Results are kept once per path to a node, so they can double at each level
                    check_max_results(self, &mut held, &nested, runner)?;
                    outcome.extend(nested);
                }
            }
        }

        // Collect all NEW outcome (from uncached focus nodes)
        let mut new_outcome = ValidationOutcome::new();
        new_outcome.extend(component_outcome.clone());
        for outcome in nested_by_focus.values() {
            new_outcome.extend(outcome.clone());
        }

        // Record new outcome in the cache per focus node
        if let Some(idx) = idx {
            // Group violations/evidences by focus node in O(M), then record each in O(1)
            let mut by_focus: HashMap<Object, ValidationOutcome> = uncached_focus_nodes
                .iter()
                .filter_map(|n| RDF::term_as_object(n).ok())
                .map(|obj| (obj, ValidationOutcome::new()))
                .collect();
            // `component_outcome`'s violations/evidences always report one of
            // `uncached_focus_nodes` verbatim as their focus (`evaluate()` derives
            // it directly from this shape's own value-node pairing), so matching by
            // `focus_node()` is safe here.
            for v in component_outcome.violations() {
                if let Some(bucket) = by_focus.get_mut(v.focus_node()) {
                    bucket.push_violation(v.clone());
                }
            }
            for e in component_outcome.evidences() {
                if let Some(bucket) = by_focus.get_mut(e.focus_node()) {
                    bucket.push_evidence(e.clone());
                }
            }

            // Nested property-shape outcomes are attributed
            // directly to the node this frame validated them on behalf of
            // (see comment above `nested_by_focus`), not by matching
            // `focus_node()` — their own violations may correctly report a
            // different, more specific node (e.g. a value node reached via a
            // path) as their focus, which would otherwise
            // never match a key here and get silently dropped from this
            // node's bucket, wrongly making it look like it conforms.
            for (node_object, nested_outcome) in &nested_by_focus {
                if let Some(bucket) = by_focus.get_mut(node_object) {
                    bucket.extend(nested_outcome.clone());
                }
            }

            // A node's per-constraint evidence (pushed above, one per
            // `sh:datatype`/`sh:minCount`/etc.) doesn't by itself say
            // anything about the *shape* as a whole. For a shape with its
            // own targets — i.e. one a user actually validates data
            // against, as opposed to an internal, target-less property
            // shape — also record one top-level evidence per conforming
            // focus node, so e.g. ":e conforms to :PersonShape" shows up
            // even though ":e" has no violations (and possibly no other
            // evidence at all, if none of its constraints happened to
            // iterate any value).
            if runner.retention().store_evidences && !self.targets().is_empty() {
                for (node_object, node_outcome) in by_focus.iter_mut() {
                    if node_outcome.conforms() {
                        let evidence = Evidence::new_shape(node_object.clone(), self.id().clone());
                        node_outcome.push_evidence(evidence.clone());
                        new_outcome.push_evidence(evidence);
                    }
                }
            }

            for (node_object, node_outcome) in by_focus {
                runner.record_validation(node_object, *idx, node_outcome);
            }
        }

        // Merge cached outcome with newly computed outcome
        cached_outcome.extend(new_outcome);
        // Counted whole, with the cut references and shape-level evidences
        check_max_results(self, &mut 0, &cached_outcome, runner)?;
        Ok(cached_outcome)
    }
}

/// Drops the evidences of `outcome` unless the report keeps them, as nothing else reads them.
fn kept<RDF: NeighsRDF>(outcome: ValidationOutcome, runner: &dyn Engine<RDF>) -> ValidationOutcome {
    if runner.retention().store_evidences {
        outcome
    } else {
        ValidationOutcome::from_violations(outcome.into_parts().0)
    }
}

/// Adds the results of `outcome`, with their details, and its evidences to `held`, and fails once
/// that is more than the engine's `max_results`.
fn check_max_results<RDF: NeighsRDF>(
    shape: &IRShape,
    held: &mut usize,
    outcome: &ValidationOutcome,
    runner: &dyn Engine<RDF>,
) -> Result<(), ValidationError> {
    let Some(max) = runner.retention().max_results else {
        return Ok(());
    };
    let results: usize = outcome.violations().iter().map(|v| 1 + v.details().len()).sum();
    *held += results + outcome.evidences().len();
    if *held > max {
        return Err(ValidationError::TooManyResults(shape.id().to_string(), max));
    }
    Ok(())
}

/// Removes the focus nodes that do not conform to all the conditions of the shape.
fn nodes_that_meet_conditions<RDF: NeighsRDF + Debug>(
    shape: &IRShape,
    store: &RDF,
    runner: &mut dyn Engine<RDF>,
    focus_nodes: &FocusNodes<RDF>,
    shapes_graph: &IRSchema,
) -> Result<FocusNodes<RDF>, ValidationError> {
    if shape.conditions().is_empty() {
        return Ok(focus_nodes.clone());
    }
    let mut nodes = Vec::new();
    'nodes: for node in focus_nodes.iter() {
        for idx in shape.conditions().iter() {
            let condition = shapes_graph.get_shape_from_idx_e(idx)?;
            let single = FocusNodes::single(node.clone());
            let outcome = condition.validate(store, runner, Some(&single), Some(shape), shapes_graph)?;
            if !outcome.conforms() {
                continue 'nodes;
            }
        }
        nodes.push(node.clone());
    }
    Ok(FocusNodes::from_iter(nodes))
}

/// Removes the focus nodes the shape is deactivated for.
fn get_active_focus_nodes<RDF: NeighsRDF + Debug>(
    shape: &IRShape,
    store: &RDF,
    runner: &mut dyn Engine<RDF>,
    focus_nodes: &FocusNodes<RDF>,
    shapes_graph: &IRSchema,
) -> Result<FocusNodes<RDF>, ValidationError> {
    match shape.deactivated() {
        Some(deactivated) => active_nodes(shape, None, deactivated, store, runner, focus_nodes, shapes_graph),
        None => Ok(focus_nodes.clone()),
    }
}

/// Removes the nodes for which `deactivated` is true. It is the `sh:deactivated` of `shape`, or of its
/// annotation at `position`.
fn active_nodes<RDF: NeighsRDF + Debug>(
    shape: &IRShape,
    position: Option<(usize, usize)>,
    deactivated: &IRNodeExpr,
    store: &RDF,
    runner: &mut dyn Engine<RDF>,
    focus_nodes: &FocusNodes<RDF>,
    shapes_graph: &IRSchema,
) -> Result<FocusNodes<RDF>, ValidationError> {
    // An expression that does not read the focus node, such as one over shnex:nodesMatching, which
    // lists all the nodes of the graph, has one value for the whole run, so it is evaluated once
    let shared = shapes_graph
        .get_idx(shape.id())
        .filter(|_| !deactivated.reads_focus(shapes_graph))
        .map(|idx| (*idx, position));

    // This shape may be validated for the shnex:nodesMatching of an expression being evaluated,
    // whose step count is put back after the ones counted here
    let outer_steps = runner.node_expr_state().steps;
    let scope = Scope::new();
    let active: Result<Vec<_>, _> = focus_nodes
        .iter()
        .filter_map(|node| {
            let off = if let Some(off) = shared.and_then(|key| runner.node_expr_state().deactivated.get(&key).copied())
            {
                Ok(off)
            } else {
                runner.node_expr_state().steps = 0;
                let off = deactivated
                    .evaluate(store, node, &scope, runner, shapes_graph)
                    .map(|values| node_expr_is_true::<RDF>(&values));
                if let (Some(key), Ok(off)) = (shared, &off) {
                    runner.node_expr_state().deactivated.insert(key, *off);
                }
                off
            };
            match off {
                Ok(true) => None,
                Ok(false) => Some(Ok(node.clone())),
                Err(e) => Some(Err(e)),
            }
        })
        .collect();
    runner.node_expr_state().steps = outer_steps;

    Ok(FocusNodes::from_iter(active?))
}

/// The value nodes of the focus nodes for which the component at `position` is not deactivated, or
/// `None` if they are all of them.
fn active_value_nodes<RDF: NeighsRDF + Debug>(
    shape: &IRShape,
    position: usize,
    store: &RDF,
    runner: &mut dyn Engine<RDF>,
    value_nodes: &ValueNodes<RDF>,
    shapes_graph: &IRSchema,
) -> Result<Option<ValueNodes<RDF>>, ValidationError> {
    let annotations = shape.annotations().of_component(position);
    let annotation = annotations
        .iter()
        .position(|a| a.deactivated.is_some() && !a.is_partial());
    let Some((i, deactivated)) = annotation.and_then(|i| Some((i, annotations[i].deactivated.as_ref()?))) else {
        return Ok(None);
    };
    let nodes = FocusNodes::from_iter(value_nodes.iter().map(|(node, _)| node.clone()));
    let active = active_nodes(
        shape,
        Some((position, i)),
        deactivated,
        store,
        runner,
        &nodes,
        shapes_graph,
    )?;
    let value_nodes = value_nodes.iter().filter(|(node, _)| active.contains(node));
    Ok(Some(ValueNodes::from_iter(
        value_nodes.map(|(node, values)| (node.clone(), values.clone())),
    )))
}

/// Applies the annotations of the component at `position` to its results. The severity and the
/// message replace the ones of the shape.
fn annotated_outcome<RDF: NeighsRDF + Debug>(
    shape: &IRShape,
    position: usize,
    store: &RDF,
    runner: &mut dyn Engine<RDF>,
    value_nodes: &ValueNodes<RDF>,
    outcome: ValidationOutcome,
    shapes_graph: &IRSchema,
) -> Result<ValidationOutcome, ValidationError> {
    let annotations = shape.annotations().of_component(position);
    if annotations.is_empty() {
        return Ok(outcome);
    }
    let (mut violations, mut evidences) = outcome.into_parts();
    for (i, annotation) in annotations.iter().enumerate() {
        if let Some(deactivated) = annotation.deactivated.as_ref().filter(|_| annotation.is_partial()) {
            let nodes = FocusNodes::from_iter(value_nodes.iter().map(|(node, _)| node.clone()));
            let position = Some((position, i));
            let active = active_nodes(shape, position, deactivated, store, runner, &nodes, shapes_graph)?;
            let active = active
                .iter()
                .map(RDF::term_as_object)
                .collect::<Result<HashSet<_>, _>>()?;
            violations.retain(|r| !annotation.applies_to(r.constraint_component()) || active.contains(r.focus_node()));
            evidences.retain(|e| !annotation.applies_to(e.constraint_component()) || active.contains(e.focus_node()));
        }
        for result in violations
            .iter_mut()
            .filter(|r| annotation.applies_to(r.constraint_component()))
        {
            result.annotate(annotation.severity.as_ref(), annotation.message.as_ref());
        }
    }
    let mut outcome = ValidationOutcome::from_violations(violations);
    for evidence in evidences {
        outcome.push_evidence(evidence);
    }
    Ok(outcome)
}

/// Validates the reifiers of the triples of each focus node. A result is about the focus node and
/// the object of the triple, and the results for the reifier itself are its details.
///
/// <https://www.w3.org/TR/shacl12-core/#ReifierShapeConstraintComponent>
fn validate_reifiers<RDF: NeighsRDF + Debug>(
    shape: &IRShape,
    store: &RDF,
    runner: &mut dyn Engine<RDF>,
    reifier_info: &ReifierInfo,
    focus_nodes: &FocusNodes<RDF>,
    shapes_graph: &IRSchema,
) -> Result<ValidationOutcome, ValidationError> {
    let mut outcome = ValidationOutcome::new();
    let component = Object::iri(ShaclVocab::sh_reifier_shape_constraint_component());
    let path = SHACLPath::iri(reifier_info.predicate().clone());
    let predicate: RDF::IRI = reifier_info.predicate().clone().into();

    for node in focus_nodes.iter() {
        // A literal is the subject of no triple, so it has no reifiers
        let Ok(subject) = RDF::term_as_subject(node) else {
            continue;
        };
        let focus = RDF::term_as_object(node)?;
        let triples = store
            .triples_with_subject_predicate(&subject, &predicate)
            .map_err(ValidationError::new_graph_error::<RDF>)?;

        for triple in triples {
            let value = RDF::term_as_object(triple.obj())?;
            let violation = |message: String| {
                ValidationResult::new(focus.clone(), component.clone(), shape.severity().clone())
                    .with_path(Some(path.clone()))
                    .with_value(Some(value.clone()))
                    .with_source(Some(shape.id().clone()))
                    .with_message(MessageMap::from(message))
            };
            let reifiers = store
                .reifiers_of_triple(&triple)
                .map_err(ValidationError::new_graph_error::<RDF>)?
                .collect::<Vec<_>>();

            for idx in reifier_info.reifier_shape() {
                if reifiers.is_empty() && reifier_info.reification_required() {
                    outcome.push_violation(violation(format!(
                        "Shape {}: the triple with value {value} has no reifier (sh:reificationRequired)",
                        shape.id()
                    )));
                    continue;
                }
                let reifier_shape = shapes_graph.get_shape_from_idx_e(idx)?;
                for reifier in &reifiers {
                    let nodes = FocusNodes::single(RDF::subject_as_term(reifier));
                    let inner = reifier_shape.validate(store, runner, Some(&nodes), Some(shape), shapes_graph)?;
                    if inner.conforms() {
                        outcome.push_evidence(
                            Evidence::new(focus.clone(), component.clone())
                                .with_path(Some(path.clone()))
                                .with_value(Some(value.clone()))
                                .with_source(Some(shape.id().clone())),
                        );
                        continue;
                    }
                    let message = format!(
                        "Shape {}: the reifier {reifier} of the triple with value {value} does not conform to node \
                         shape {} (sh:reifierShape)",
                        shape.id(),
                        reifier_shape.id()
                    );
                    let (violations, _) = inner.into_parts();
                    let details = violations.into_iter().map(ValidationResult::without_details).collect();
                    outcome.push_violation(violation(message).with_details(details));
                }
            }
        }
    }
    Ok(outcome)
}

use crate::error::ValidationError;
use crate::ir::components::Closed;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::NativeValidator;
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome, ValidationResult};
use rudof_iri::IriS;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Term;
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::RdfVocab;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::HashSet;
use std::fmt::Debug;

#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
#[cfg(feature = "sparql")]
use indoc::formatdoc;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;

/// Each value node with its focus node. In a node shape, they are the same node.
fn closed_nodes<S: NeighsRDF>(value_nodes: &ValueNodes<S>) -> impl Iterator<Item = (&S::Term, &S::Term)> {
    value_nodes
        .iter()
        .flat_map(|(focus, nodes)| nodes.iter().map(move |node| (focus, node)))
}

/// The properties that a value node can have.
fn allowed_properties<S: NeighsRDF>(
    closed: &Closed,
    shape: &IRShape,
    store: &S,
    node: &S::Term,
    shapes_graph: &IRSchema,
) -> Result<HashSet<IriS>, ValidationError> {
    if !closed.by_types() {
        return Ok(shape.allowed_properties());
    }
    let mut allowed: HashSet<_> = closed.ignored_properties().iter().cloned().collect();
    allowed.insert(RdfVocab::rdf_type().clone());
    for class in store.objects_for(node, &RdfVocab::rdf_type().into())? {
        allowed.extend(shapes_graph.properties_by_type(&S::term_as_object(&class)?).cloned());
    }
    Ok(allowed)
}

impl<S: NeighsRDF + Debug + 'static> NativeValidator<S> for Closed {
    fn validate_native(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        _: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        if !self.is_closed() {
            return Ok(ValidationOutcome::new());
        }

        let component_obj = Object::iri(component.into());
        let mut outcome = ValidationOutcome::new();

        for (fnode, vnode) in closed_nodes(value_nodes) {
            let subject = match S::term_as_subject(vnode) {
                Ok(subj) => subj,
                Err(_) => continue,
            };

            let allowed_props = allowed_properties(self, shape, store, vnode, shapes_graph)?;
            let triples = store
                .triples_with_subject(&subject)
                .map_err(ValidationError::new_graph_error::<S>)?;

            let focus_obj = S::term_as_object(fnode)?;
            let mut disallowed_found = false;

            for triple in triples {
                let (_, pred, obj) = triple.into_components();
                let pred_iri = pred.into();
                if !allowed_props.contains(&pred_iri) {
                    disallowed_found = true;
                    let value = S::term_as_object(&obj).ok();
                    let vr = ValidationResult::new(focus_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(Some(SHACLPath::iri(pred_iri)))
                        .with_value(value);
                    outcome.push_violation(vr);
                }
            }

            if !disallowed_found {
                let ev = Evidence::new(focus_obj, component_obj.clone()).with_source(Some(shape.id().clone()));
                outcome.push_evidence(ev);
            }
        }

        Ok(outcome)
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for Closed {
    fn validate_sparql(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        _: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        if !self.is_closed() {
            return Ok(ValidationOutcome::new());
        }

        let component_obj = Object::iri(component.into());
        let mut outcome = ValidationOutcome::new();

        for (fnode, vnode) in closed_nodes(value_nodes) {
            let subject = match S::term_as_subject(vnode) {
                Ok(s) => s,
                Err(_) => continue,
            };
            let allowed_props = allowed_properties(self, shape, store, vnode, shapes_graph)?;
            let not_in_clause = if allowed_props.is_empty() {
                String::new()
            } else {
                let iris = allowed_props
                    .iter()
                    .map(|iri| format!("<{iri}>"))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(" FILTER (?p NOT IN ({iris}))")
            };
            let focus_obj = S::term_as_object(fnode)?;

            let triples_iter: Box<dyn Iterator<Item = (Object, Option<Object>)>> = if vnode.is_blank_node() {
                let triples = store
                    .triples_with_subject(&subject)
                    .map_err(ValidationError::new_graph_error::<S>)?;
                Box::new(triples.into_iter().filter_map(|t| {
                    let (_, pred, obj) = t.into_components();
                    let pred_iri = pred.into();
                    if allowed_props.contains(&pred_iri) {
                        None
                    } else {
                        Some((Object::Iri(pred_iri), S::term_as_object(&obj).ok()))
                    }
                }))
            } else {
                let query = formatdoc! {"
                    SELECT ?p ?o WHERE {{ {} ?p ?o .{} }}
                ", vnode, not_in_clause};

                let solutions = store
                    .query_select(&query)
                    .map_err(ValidationError::select_query_error::<S>)?;

                let mut rows: Vec<(Object, Option<Object>)> = Vec::new();
                for sol in solutions.iter() {
                    let pred_term = match sol.find_solution("p") {
                        Some(t) => t,
                        None => continue,
                    };
                    let pred_obj = match S::term_as_object(pred_term) {
                        Ok(obj @ Object::Iri(_)) => obj,
                        _ => continue,
                    };
                    let value = sol.find_solution("o").and_then(|t| S::term_as_object(t).ok());
                    rows.push((pred_obj, value));
                }
                Box::new(rows.into_iter())
            };

            let mut disallowed_found = false;
            for (pred_obj, value) in triples_iter {
                disallowed_found = true;
                let path = match &pred_obj {
                    Object::Iri(iri) => Some(SHACLPath::iri(iri.clone())),
                    _ => None,
                };
                let vr = ValidationResult::new(focus_obj.clone(), component_obj.clone(), shape.severity().clone())
                    .with_source(Some(shape.id().clone()))
                    .with_path(path)
                    .with_value(value);
                outcome.push_violation(vr);
            }

            if !disallowed_found {
                let ev = Evidence::new(focus_obj, component_obj.clone()).with_source(Some(shape.id().clone()));
                outcome.push_evidence(ev);
            }
        }

        Ok(outcome)
    }
}

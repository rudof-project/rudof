//! The execution of a rule set.

use crate::ir::{IRNodeExpr, IRRule, IRRuleKind, IRSchema, IRShape, RecursionSemantics, node_expr_is_true};
use crate::node_functions::Scope;
#[cfg(feature = "sparql")]
use crate::node_functions::query_functions;
use crate::rules::RulesError;
use crate::validator::engine::Engine;
use crate::validator::engine::NativeEngine;
use crate::validator::engine::Validate;
use crate::validator::engine::focus_nodes_ops::FocusNodesOps;
use crate::validator::nodes::FocusNodes;
use oxrdf::{Graph, NamedNode, NamedOrBlankNode, Term, Triple};
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfVocabulary, ShaclVocab};
use rudof_rdf::rdf_impl::OxigraphInMemory;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_impl::QueryFunctions;
use rust_decimal::Decimal;
use std::collections::{BTreeMap, HashSet};

/// The number of iterations over the rules of a layer after which the execution fails.
pub const MAX_ITERATIONS: usize = 1_000;

/// The state of the execution of a rule set.
pub(crate) struct Execution<'a> {
    ir: &'a IRSchema,
    base: Graph,
    inferred: Graph,
    /// The triples that rules inferred, also when they were already in the inference graph
    by_rules: HashSet<Triple>,
    max_iterations: usize,
    #[cfg(feature = "sparql")]
    functions: QueryFunctions,
}

impl<'a> Execution<'a> {
    pub(crate) fn new(ir: &'a IRSchema, base: Graph) -> Self {
        Self {
            ir,
            base,
            inferred: Graph::new(),
            by_rules: HashSet::new(),
            max_iterations: MAX_ITERATIONS,
            #[cfg(feature = "sparql")]
            functions: query_functions(ir),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_max_iterations(mut self, max_iterations: usize) -> Self {
        self.max_iterations = max_iterations;
        self
    }

    /// Executes `rules`, which must not be deactivated, and returns the inference graph.
    pub(crate) fn run(mut self, rules: &[&IRRule]) -> Result<Graph, RulesError> {
        let mut layers: BTreeMap<Decimal, Vec<&IRRule>> = BTreeMap::new();
        for rule in rules {
            layers.entry(rule.layer.normalize()).or_default().push(rule);
        }

        for rules in layers.values() {
            let derived = self.add_derived_triples(rules)?;

            let (run_once, iterating): (Vec<&IRRule>, Vec<&IRRule>) = rules.iter().partition(|r| r.run_once);
            self.iteration(&run_once)?;
            let mut iterations = 0;
            while self.iteration(&iterating)? {
                iterations += 1;
                if iterations >= self.max_iterations {
                    return Err(RulesError::MaxIterations(self.max_iterations));
                }
            }

            let not_inferred: Vec<Triple> = derived.into_iter().filter(|t| !self.by_rules.contains(t)).collect();
            self.delete_with_annotations(&not_inferred);
        }

        let temporary = self.temporary_triples();
        self.delete_with_annotations(&temporary);
        Ok(self.inferred)
    }

    fn snapshot(&self) -> Result<Snapshot<'_>, RulesError> {
        Snapshot::new(
            &self.base,
            &self.inferred,
            self.ir,
            #[cfg(feature = "sparql")]
            &self.functions,
        )
    }

    /// Executes one iteration over `rules`, and returns whether it inferred new triples.
    fn iteration(&mut self, rules: &[&IRRule]) -> Result<bool, RulesError> {
        let mut groups: BTreeMap<Decimal, Vec<&IRRule>> = BTreeMap::new();
        for rule in rules {
            groups.entry(rule.order.normalize()).or_default().push(rule);
        }

        let mut changed = false;
        for group in groups.values() {
            let snapshot = self.snapshot()?;
            let mut triples = Vec::new();
            for rule in group {
                triples.extend(snapshot.execute(rule, self.ir)?);
            }
            for triple in triples {
                if !self.base.contains(&triple) && self.inferred.insert(&triple) {
                    changed = true;
                }
                self.by_rules.insert(triple);
            }
        }
        Ok(changed)
    }

    /// Adds the expected derived triples of `rules` to the inference graph, and returns those it added.
    fn add_derived_triples(&mut self, rules: &[&IRRule]) -> Result<Vec<Triple>, RulesError> {
        let predicates: HashSet<&str> = rules
            .iter()
            .flat_map(|r| r.expected_predicates.iter().map(|p| p.as_str()))
            .collect();
        if predicates.is_empty() {
            return Ok(Vec::new());
        }

        let snapshot = self.snapshot()?;
        let triples = snapshot
            .derived_triples(&predicates, self.ir)
            .map_err(RulesError::DerivedTriples)?;
        let mut added = Vec::new();
        for triple in triples {
            if !self.base.contains(&triple) && self.inferred.insert(&triple) {
                added.push(triple);
            }
        }
        Ok(added)
    }

    /// The inferred triples that a reifier with `sh:tempTriple true` reifies.
    fn temporary_triples(&self) -> Vec<Triple> {
        let temp_triple = NamedNode::new_unchecked(format!("{}tempTriple", ShaclVocab::BASE));
        let reifies = NamedNode::new_unchecked(RdfVocab::RDF_REIFIES);
        let mut out = Vec::new();
        for t in self.inferred.triples_for_predicate(&temp_triple) {
            if !is_true(t.object) {
                continue;
            }
            for reified in self.inferred.objects_for_subject_predicate(t.subject, &reifies) {
                if let oxrdf::TermRef::Triple(triple) = reified {
                    out.push(triple.as_ref().into_owned());
                }
            }
        }
        out
    }

    /// Deletes `triples` and their triple annotations from the inference graph.
    fn delete_with_annotations(&mut self, triples: &[Triple]) {
        let reifies = NamedNode::new_unchecked(RdfVocab::RDF_REIFIES);
        let mut annotations = Vec::new();
        for triple in triples {
            let term = Term::Triple(Box::new(triple.clone()));
            for reifier in self.inferred.subjects_for_predicate_object(&reifies, &term) {
                annotations.extend(
                    self.inferred
                        .triples_for_subject(reifier)
                        .map(oxrdf::TripleRef::into_owned),
                );
            }
        }
        for triple in triples.iter().chain(&annotations) {
            self.inferred.remove(triple);
        }
    }
}

fn is_true(term: oxrdf::TermRef<'_>) -> bool {
    matches!(term, oxrdf::TermRef::Literal(lit) if lit.value() == "true" || lit.value() == "1")
}

/// The evaluation graph as it is when the execution of a rule starts.
struct Snapshot<'a> {
    base: &'a Graph,
    graph: OxigraphInMemory,
    evaluation: Graph,
}

impl<'a> Snapshot<'a> {
    fn new(
        base: &'a Graph,
        inferred: &Graph,
        ir: &IRSchema,
        #[cfg(feature = "sparql")] functions: &QueryFunctions,
    ) -> Result<Self, RulesError> {
        let mut evaluation = base.clone();
        evaluation.extend(inferred);
        let mut graph = OxigraphInMemory::empty();
        for t in &evaluation {
            // Adding to an in-memory graph does not fail
            let _ = graph.add_triple(t.subject.into_owned(), t.predicate.into_owned(), t.object.into_owned());
        }
        // Without a store, each query has no solutions
        #[cfg(feature = "sparql")]
        if ir.uses_sparql() {
            graph.ensure_store().map_err(|e| RulesError::BaseGraph(e.to_string()))?;
        }
        #[cfg(not(feature = "sparql"))]
        let _ = ir;
        #[cfg(feature = "sparql")]
        graph.set_query_functions(functions.clone());
        Ok(Self {
            base,
            graph,
            evaluation,
        })
    }

    /// The triples that `rule` infers.
    fn execute(&self, rule: &IRRule, ir: &IRSchema) -> Result<Vec<Triple>, RulesError> {
        let name = rule.id.to_string();
        let mut engine = NativeEngine::new(RecursionSemantics::default());
        let focus_nodes = if rule.is_global() {
            None
        } else {
            Some(self.focus_nodes(rule, ir, &mut engine)?)
        };
        match &rule.kind {
            IRRuleKind::Unsupported(types) => Err(RulesError::UnsupportedRuleType {
                rule: name,
                types: types.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
            }),
            IRRuleKind::Invalid(msg) => Err(RulesError::InvalidRule {
                rule: name,
                msg: msg.clone(),
            }),
            IRRuleKind::Triple(exprs) => {
                let mut out = Vec::new();
                let foci: Vec<Option<Term>> = match focus_nodes {
                    None => vec![None],
                    Some(nodes) => nodes.into_iter().map(Some).collect(),
                };
                for focus in foci {
                    let mut eval = |expr: &Option<IRNodeExpr>| -> Result<Vec<Term>, RulesError> {
                        match (expr, &focus) {
                            (None, None) => Ok(Vec::new()),
                            (None, Some(f)) => Ok(vec![f.clone()]),
                            (Some(expr), focus) => self.evaluate(expr, focus.as_ref(), ir, &mut engine, &name),
                        }
                    };
                    let (ss, ps, os) = (eval(&exprs.subject)?, eval(&exprs.predicate)?, eval(&exprs.object)?);
                    for s in &ss {
                        for p in &ps {
                            for o in &os {
                                if let Some(t) = triple(s, p, o) {
                                    out.push(t);
                                }
                            }
                        }
                    }
                }
                Ok(out)
            },
            IRRuleKind::Sparql(query) => self.sparql(query, focus_nodes, &name),
        }
    }

    #[cfg(feature = "sparql")]
    fn sparql(
        &self,
        query: &crate::ast::SparqlRuleQuery,
        focus_nodes: Option<Vec<Term>>,
        name: &str,
    ) -> Result<Vec<Triple>, RulesError> {
        let store = super::sparql::RuleStore::new(&self.evaluation, self.base).map_err(|msg| RulesError::Sparql {
            rule: name.to_owned(),
            msg,
        })?;
        let foci: Vec<Option<Term>> = match focus_nodes {
            None => vec![None],
            Some(nodes) => nodes.into_iter().map(Some).collect(),
        };
        let mut out = Vec::new();
        for focus in foci {
            let triples = store
                .construct(query, focus.as_ref(), &self.graph)
                .map_err(|msg| RulesError::Sparql {
                    rule: name.to_owned(),
                    msg,
                })?;
            out.extend(triples);
        }
        Ok(out)
    }

    #[cfg(not(feature = "sparql"))]
    fn sparql(
        &self,
        _query: &crate::ast::SparqlRuleQuery,
        _focus_nodes: Option<Vec<Term>>,
        name: &str,
    ) -> Result<Vec<Triple>, RulesError> {
        let _ = (&self.evaluation, self.base);
        Err(RulesError::SparqlNotEnabled(name.to_owned()))
    }

    /// The target nodes of the active shapes of `rule` that conform to its conditions.
    fn focus_nodes(&self, rule: &IRRule, ir: &IRSchema, engine: &mut NativeEngine) -> Result<Vec<Term>, RulesError> {
        let err = |msg: String| RulesError::FocusNodes {
            rule: rule.id.to_string(),
            msg,
        };
        let mut nodes: Vec<Term> = Vec::new();
        let mut seen = HashSet::new();
        for idx in &rule.shapes {
            let shape = ir.get_shape_from_idx_e(idx).map_err(|e| err(e.to_string()))?;
            let targets = shape
                .focus_nodes(&self.graph, engine, ir)
                .map_err(|e| err(e.to_string()))?;
            for node in targets {
                if seen.contains(&node) || self.deactivated(shape, &node, ir, engine).map_err(err)? {
                    continue;
                }
                seen.insert(node.clone());
                nodes.push(node);
            }
        }

        let mut out = Vec::new();
        for node in nodes {
            let mut conforms = true;
            for idx in &rule.conditions {
                let shape = ir.get_shape_from_idx_e(idx).map_err(|e| err(e.to_string()))?;
                let outcome = shape
                    .validate(
                        &self.graph,
                        engine,
                        Some(&FocusNodes::single(node.clone())),
                        Some(shape),
                        ir,
                    )
                    .map_err(|e| err(e.to_string()))?;
                if !outcome.conforms() {
                    conforms = false;
                    break;
                }
            }
            if conforms {
                out.push(node);
            }
        }
        Ok(out)
    }

    /// Whether `shape` is deactivated for `node`.
    fn deactivated(
        &self,
        shape: &IRShape,
        node: &Term,
        ir: &IRSchema,
        engine: &mut NativeEngine,
    ) -> Result<bool, String> {
        let Some(expr) = shape.deactivated() else {
            return Ok(false);
        };
        Engine::<OxigraphInMemory>::node_expr_state(engine).steps = 0;
        let values = expr
            .evaluate(&self.graph, node, &Scope::new(), engine, ir)
            .map_err(|e| e.to_string())?;
        Ok(node_expr_is_true::<OxigraphInMemory>(&values))
    }

    fn evaluate(
        &self,
        expr: &IRNodeExpr,
        focus: Option<&Term>,
        ir: &IRSchema,
        engine: &mut NativeEngine,
        rule: &str,
    ) -> Result<Vec<Term>, RulesError> {
        // A global rule has no focus node, which an expression that reads it does not find
        let no_focus = Term::NamedNode(NamedNode::new_unchecked(RdfVocab::RDF_NIL));
        let focus = focus.unwrap_or(&no_focus);
        Engine::<OxigraphInMemory>::node_expr_state(engine).steps = 0;
        expr.evaluate(&self.graph, focus, &Scope::new(), engine, ir)
            .map_err(|e| RulesError::NodeExpr {
                rule: rule.to_owned(),
                msg: e.to_string(),
            })
    }

    /// The triples of the values of `sh:values` and `sh:defaultValue` of the property shapes
    /// whose path is one of `predicates`, for their focus nodes.
    fn derived_triples(&self, predicates: &HashSet<&str>, ir: &IRSchema) -> Result<Vec<Triple>, String> {
        let mut engine = NativeEngine::new(RecursionSemantics::default());
        let mut out = Vec::new();
        for (_, shape) in ir.iter_with_targets() {
            let focus_nodes: Vec<Term> = shape
                .focus_nodes(&self.graph, &mut engine, ir)
                .map_err(|e| e.to_string())?
                .into_iter()
                .collect();
            let mut property_shapes: Vec<&IRShape> = vec![shape];
            for idx in shape.property_shapes() {
                property_shapes.push(ir.get_shape_from_idx_e(idx).map_err(|e| e.to_string())?);
            }
            for property_shape in property_shapes {
                let IRShape::PropertyShape(ps) = property_shape else {
                    continue;
                };
                let SHACLPath::Predicate { pred } = ps.path() else {
                    continue;
                };
                if !predicates.contains(pred.as_str()) || (ps.values().is_none() && ps.default_value().is_none()) {
                    continue;
                }
                let predicate = NamedNode::new_unchecked(pred.as_str());
                for focus in &focus_nodes {
                    if self.deactivated(property_shape, focus, ir, &mut engine)? {
                        continue;
                    }
                    let Ok(subject) = NamedOrBlankNode::try_from(focus.clone()) else {
                        continue;
                    };
                    let mut values: Vec<Term> = self
                        .evaluation
                        .objects_for_subject_predicate(&subject, &predicate)
                        .map(oxrdf::TermRef::into_owned)
                        .collect();
                    let mut derived = Vec::new();
                    if let Some(expr) = ps.values() {
                        derived = self
                            .evaluate(expr, Some(focus), ir, &mut engine, "")
                            .map_err(|e| e.to_string())?;
                    }
                    values.extend(derived.iter().cloned());
                    if values.is_empty()
                        && let Some(expr) = ps.default_value()
                    {
                        derived = self
                            .evaluate(expr, Some(focus), ir, &mut engine, "")
                            .map_err(|e| e.to_string())?;
                    }
                    out.extend(
                        derived
                            .into_iter()
                            .map(|v| Triple::new(subject.clone(), predicate.clone(), v)),
                    );
                }
            }
        }
        Ok(out)
    }
}

/// The triple `s p o`, unless it is ill-formed.
fn triple(s: &Term, p: &Term, o: &Term) -> Option<Triple> {
    let subject = NamedOrBlankNode::try_from(s.clone()).ok()?;
    let Term::NamedNode(predicate) = p else {
        return None;
    };
    Some(Triple::new(subject, predicate.clone(), o.clone()))
}

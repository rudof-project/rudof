//! SHACL 1.2 inference rules.
//!
//! [`infer`] executes the rules of a shapes graph on a data graph, the base graph, and returns the
//! inferred triples: the triples that the rules produce and that are not in the base graph.
//! See <https://www.w3.org/TR/shacl12-inference-rules/>.

mod engine;
mod error;
mod inference_graph;
#[cfg(feature = "sparql")]
mod sparql;
#[cfg(test)]
mod tests;

pub use engine::MAX_ITERATIONS;
pub use error::RulesError;
pub use inference_graph::InferenceGraph;

use crate::ir::{IRRule, IRSchema};
use engine::Execution;
use oxrdf::{Graph, NamedNode, NamedOrBlankNode, Term, Triple};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::Triple as _;
use rudof_rdf::rdf_core::{BuildRDF, NeighsRDF, Rdf};
use std::collections::HashSet;
use std::fmt::Debug;

/// The IRI of the entailment regime that executes the default rule set.
pub const RULES_ENTAILMENT: &str = "http://www.w3.org/ns/shacl#RulesEntailment";

/// The rules that an execution runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RuleSelection {
    /// The default rule set: every rule of the shapes graph.
    #[default]
    All,
    /// The rules of these rule sets, and of the rule sets that they include.
    /// `sh:RulesEntailment` among them stands for the default rule set.
    RuleSets(Vec<Object>),
}

impl RuleSelection {
    /// The rules that the values of `sh:entailment` in the shapes graph select, if there is one.
    pub fn entailment(schema: &IRSchema) -> Option<Self> {
        let entailments = &schema.rules().entailments;
        (!entailments.is_empty()).then(|| Self::RuleSets(entailments.clone()))
    }
}

/// Executes the default rule set of `schema` on the base graph `data`.
///
/// # Errors
///
/// Returns a [`RulesError`] when the execution of the rule set produces a failure.
pub fn infer<RDF: NeighsRDF + Debug>(schema: &IRSchema, data: &RDF) -> Result<InferenceGraph, RulesError> {
    infer_with(schema, data, &RuleSelection::All)
}

/// Executes the rules of `schema` that `selection` selects on the base graph `data`.
///
/// # Errors
///
/// Returns a [`RulesError`] when the execution of the rule set produces a failure.
pub fn infer_with<RDF: NeighsRDF + Debug>(
    schema: &IRSchema,
    data: &RDF,
    selection: &RuleSelection,
) -> Result<InferenceGraph, RulesError> {
    let rules = select(schema, selection)?;
    if rules.is_empty() {
        return Ok(InferenceGraph::default());
    }
    let base = base_graph(data)?;
    Execution::new(schema, base).run(&rules).map(InferenceGraph::new)
}

/// Executes the rules that the values of `sh:entailment` in `schema` select, and adds the
/// inferred triples to `data`, which validation then uses as the data graph.
///
/// Returns `None`, and leaves `data` as it is, if `schema` has no value for `sh:entailment`.
///
/// # Errors
///
/// Returns a [`RulesError`] when the execution of the rule set produces a failure, or when a value
/// of `sh:entailment` is neither `sh:RulesEntailment` nor a rule set.
pub fn entail<RDF: NeighsRDF + BuildRDF + Debug>(
    schema: &IRSchema,
    data: &mut RDF,
) -> Result<Option<InferenceGraph>, RulesError> {
    let Some(selection) = RuleSelection::entailment(schema) else {
        return Ok(None);
    };
    let inferred = infer_with(schema, data, &selection)?;
    let err = |e: &dyn std::fmt::Display| RulesError::BaseGraph(e.to_string());
    for t in inferred.graph() {
        let subject: Object = Term::from(t.subject.into_owned()).try_into().map_err(|e| err(&e))?;
        let subject = RDF::term_as_subject(&RDF::object_as_term(&subject)).map_err(|e| err(&e))?;
        let predicate: RDF::IRI = IriS::new_unchecked(t.predicate.as_str()).into();
        let object: Object = t.object.into_owned().try_into().map_err(|e| err(&e))?;
        data.add_triple(subject, predicate, RDF::object_as_term(&object))
            .map_err(|e| err(&e))?;
    }
    Ok(Some(inferred))
}

/// The active rules that `selection` selects. Fails if one of them, or one of the rule sets that
/// select them, needs a rule processor.
fn select<'a>(schema: &'a IRSchema, selection: &RuleSelection) -> Result<Vec<&'a IRRule>, RulesError> {
    let rules = schema.rules();
    let rules_entailment = Object::iri(IriS::new_unchecked(RULES_ENTAILMENT));

    let (all, rule_sets) = match selection {
        RuleSelection::All => (true, Vec::new()),
        RuleSelection::RuleSets(roots) => {
            let mut pending: Vec<&Object> = roots.iter().filter(|r| **r != rules_entailment).collect();
            let mut seen: Vec<&Object> = Vec::new();
            while let Some(node) = pending.pop() {
                if seen.contains(&node) {
                    continue;
                }
                let rule_set = rules
                    .rule_sets
                    .get(node)
                    .ok_or_else(|| RulesError::UnknownRuleSet(node.to_string()))?;
                seen.push(node);
                pending.extend(rule_set.includes.iter());
            }
            (roots.contains(&rules_entailment), seen)
        },
    };

    // The default rule set has all the rules, and so the processors of all the rule sets apply
    let checked: Vec<&Object> = if all {
        rules.rule_sets.keys().collect()
    } else {
        rule_sets.clone()
    };
    for node in checked {
        if let Some(processor) = rules.rule_sets[node].rule_processors.first() {
            return Err(unsupported_processor(node, processor));
        }
    }

    let members: HashSet<&Object> = rule_sets
        .iter()
        .flat_map(|node| rules.rule_sets[*node].rules.iter())
        .collect();
    let mut active = Vec::new();
    for rule in rules.rules.iter().filter(|r| all || members.contains(&r.id)) {
        if rule.deactivated {
            continue;
        }
        if let Some(processor) = rule.rule_processors.first() {
            return Err(unsupported_processor(&rule.id, processor));
        }
        active.push(rule);
    }
    Ok(active)
}

fn unsupported_processor(node: &Object, processor: &Object) -> RulesError {
    RulesError::UnsupportedRuleProcessor {
        node: node.to_string(),
        processor: processor.to_string(),
    }
}

/// The triples of `data`.
fn base_graph<RDF: NeighsRDF>(data: &RDF) -> Result<Graph, RulesError> {
    let err = |e: &dyn std::fmt::Display| RulesError::BaseGraph(e.to_string());
    let mut graph = Graph::new();
    for t in data.triples().map_err(|e| err(&e))? {
        let (s, p, o) = t.into_components();
        let subject: Term = RDF::subject_as_node(&s).map_err(|e| err(&e))?.into();
        let subject = NamedOrBlankNode::try_from(subject).map_err(|e| err(&e))?;
        let predicate: IriS = p.into();
        let object: Term = <RDF as Rdf>::term_as_object(&o).map_err(|e| err(&e))?.into();
        graph.insert(&Triple::new(
            subject,
            NamedNode::new_unchecked(predicate.as_str()),
            object,
        ));
    }
    Ok(graph)
}

mod max_list_length;
mod member_shape;
mod min_list_length;
mod unique_members;

use crate::error::ValidationError;
use crate::ir::{IRComponent, IRShape};
use crate::validator::constraints::violation;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome, ValidationResult};
use rudof_rdf::rdf_core::term::{Object, Term};
use rudof_rdf::rdf_core::vocabs::RdfVocab;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::HashSet;

/// The members of a [SHACL list](https://www.w3.org/TR/shacl12-core/#syntax-rule-SHACL-list), or
/// `None` if `node` is not one. The nodes of the list can have other properties.
fn shacl_list<S: NeighsRDF>(store: &S, node: &S::Term) -> Result<Option<Vec<S::Term>>, ValidationError> {
    let first: S::IRI = RdfVocab::rdf_first().into();
    let rest: S::IRI = RdfVocab::rdf_rest().into();
    let nil: S::Term = RdfVocab::rdf_nil().clone().into();

    let mut members = Vec::new();
    let mut seen = HashSet::new();
    let mut current = node.clone();
    while current != nil {
        if !(current.is_iri() || current.is_blank_node()) || !seen.insert(current.clone()) {
            return Ok(None);
        }
        let mut firsts = store.objects_for(&current, &first)?.into_iter();
        let mut rests = store.objects_for(&current, &rest)?.into_iter();
        let (Some(member), None, Some(next), None) = (firsts.next(), firsts.next(), rests.next(), rests.next()) else {
            return Ok(None);
        };
        members.push(member);
        current = next;
    }
    Ok(Some(members))
}

/// Why a list does not satisfy a constraint: the message, and a result for each member that fails.
struct ListFailure {
    message: String,
    details: Vec<ValidationResult>,
}

impl ListFailure {
    fn new(message: String) -> Self {
        ListFailure {
            message,
            details: Vec::new(),
        }
    }
}

/// Checks that each value node is a SHACL list whose members pass `check`, which also gets the focus node.
fn validate_lists<S: NeighsRDF>(
    component: &IRComponent,
    shape: &IRShape,
    store: &S,
    value_nodes: &ValueNodes<S>,
    maybe_path: Option<&SHACLPath>,
    mut check: impl FnMut(&Object, Vec<S::Term>) -> Result<Option<ListFailure>, ValidationError>,
) -> Result<ValidationOutcome, ValidationError> {
    let mut outcome = ValidationOutcome::new();
    for (fnode, nodes) in value_nodes.iter() {
        let focus = S::term_as_object(fnode)?;
        for node in nodes.iter() {
            let failure = match shacl_list(store, node)? {
                Some(members) => check(&focus, members)?,
                None => Some(ListFailure::new(format!("{node} is not a SHACL list"))),
            };
            let value = S::term_as_object(node).ok();
            if let Some(ListFailure { message, details }) = failure {
                outcome.push_violation(
                    violation(component, shape, focus.clone(), maybe_path, &message)
                        .with_value(value)
                        .with_details(details),
                );
            } else {
                outcome.push_evidence(
                    Evidence::new(focus.clone(), Object::iri(component.into()))
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value),
                );
            }
        }
    }
    Ok(outcome)
}

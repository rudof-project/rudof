use super::{ListFailure, validate_lists};
use crate::error::ValidationError;
use crate::ir::components::UniqueMembers;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, violation};
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::HashSet;
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for UniqueMembers {
    fn validate(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        validate_lists(component, shape, store, value_nodes, maybe_path, |focus, members| {
            if !self.unique_members() {
                return Ok(None);
            }
            let mut seen = HashSet::new();
            let mut repeated = HashSet::new();
            let mut failure = ListFailure::new("The list has repeated members".to_owned());
            for member in members {
                if !seen.insert(member.clone()) && repeated.insert(member.clone()) {
                    let msg = format!("{member} is repeated in the list");
                    let detail = violation(component, shape, focus.clone(), maybe_path, &msg);
                    failure.details.push(detail.with_value(S::term_as_object(&member).ok()));
                }
            }
            Ok((!failure.details.is_empty()).then_some(failure))
        })
    }
}

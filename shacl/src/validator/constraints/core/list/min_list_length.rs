use super::{ListFailure, validate_lists};
use crate::error::ValidationError;
use crate::ir::components::MinListLength;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::Validator;
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for MinListLength {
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
        validate_lists(component, shape, store, value_nodes, maybe_path, |_, members| {
            let n = members.len() as isize;
            Ok((n < self.min_list_length()).then(|| {
                ListFailure::new(format!(
                    "The list has {n} members, expected at least {}",
                    self.min_list_length()
                ))
            }))
        })
    }
}

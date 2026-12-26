use super::in_constraint::is_lang_string_in;
use crate::error::ValidationError;
use crate::ir::components::HasValue;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, validate_with_message};
use crate::validator::engine::Engine;
use crate::validator::iteration::FocusNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for HasValue {
    fn validate(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        _: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        validate_with_message(
            component,
            shape,
            value_nodes,
            FocusNodeIteration,
            |t| {
                let value_term = &S::object_as_term(self.value());
                let is_value = |v: &S::Term| {
                    v == value_term || is_lang_string_in(S::term_as_object(v).ok(), std::slice::from_ref(self.value()))
                };
                !t.iter().any(is_value)
            },
            // sh:value is empty, as no value node is at fault, so the message lists them
            |values| {
                let mut shown: Vec<String> = values
                    .iter()
                    .map(|v| S::term_as_object(v).map_or_else(|_| v.to_string(), |o| o.to_string()))
                    .collect();
                shown.sort();
                if shown.is_empty() {
                    format!("HasValue({}) not satisfied, there are no value nodes", self.value())
                } else {
                    format!(
                        "HasValue({}) not satisfied, the value nodes are: {}",
                        self.value(),
                        shown.join(", ")
                    )
                }
            },
            maybe_path,
        )
    }
}

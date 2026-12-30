use super::{ListFailure, validate_lists};
use crate::error::ValidationError;
use crate::ir::components::MemberShape;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::Validator;
use crate::validator::constraints::core::shape_based::validate_node;
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{ValidationOutcome, ValidationResult};
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for MemberShape {
    fn validate(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        engine: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let member_shape = shapes_graph.get_shape_from_idx_e(&self.shape())?;
        validate_lists(component, shape, store, value_nodes, maybe_path, |_, members| {
            let mut failure = ListFailure::new(format!(
                "The list has members that do not conform to the shape {}",
                member_shape.id()
            ));
            for member in &members {
                let inner = validate_node(member, self.shape(), store, engine, shape, shapes_graph)?;
                let details = inner.violations().iter().cloned();
                failure.details.extend(details.map(ValidationResult::without_details));
            }
            Ok((!failure.details.is_empty()).then_some(failure))
        })
    }
}

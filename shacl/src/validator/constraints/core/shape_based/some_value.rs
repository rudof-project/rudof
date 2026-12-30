use super::validate_node;
use crate::error::ValidationError;
use crate::ir::components::SomeValue;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, violation};
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome};
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for SomeValue {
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
        let some_shape = shapes_graph.get_shape_from_idx_e(&self.shape())?;
        let mut outcome = ValidationOutcome::new();

        for (fnode, nodes) in value_nodes.iter() {
            let focus = S::term_as_object(fnode)?;
            let mut conforms = false;
            let mut failure = None;
            for node in nodes.iter() {
                match validate_node(node, self.shape(), store, engine, shape, shapes_graph) {
                    Ok(inner) if inner.conforms() => {
                        conforms = true;
                        break;
                    },
                    Ok(_) => {},
                    // The nodes have no order, so a failure only counts if no node conforms
                    Err(e) => failure = Some(e),
                }
            }
            if conforms {
                let evidence = Evidence::new(focus, Object::iri(component.into()));
                outcome.push_evidence(
                    evidence
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned()),
                );
            } else if let Some(e) = failure {
                return Err(e);
            } else {
                let msg = format!("No value conforms to the shape {} (sh:someValue)", some_shape.id());
                outcome.push_violation(violation(component, shape, focus, maybe_path, &msg));
            }
        }

        Ok(outcome)
    }
}

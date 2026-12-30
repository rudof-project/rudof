mod node;
mod qualified_value_shape;
mod some_value;

use crate::error::ValidationError;
use crate::ir::{IRSchema, IRShape, ShapeLabelIdx};
use crate::validator::engine::{Engine, Validate};
use crate::validator::nodes::FocusNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::NeighsRDF;
use std::fmt::Debug;

/// Validates one node with the shape that a component of `source_shape` names.
pub(super) fn validate_node<S: NeighsRDF + Debug>(
    node: &S::Term,
    shape_idx: ShapeLabelIdx,
    store: &S,
    engine: &mut dyn Engine<S>,
    source_shape: &IRShape,
    shapes_graph: &IRSchema,
) -> Result<ValidationOutcome, ValidationError> {
    let object = S::term_as_object(node)?;
    if engine.has_validated(&object, shape_idx) {
        return Ok(engine.get_cached_outcome(&object, shape_idx).unwrap_or_default());
    }
    let shape = shapes_graph.get_shape_from_idx_e(&shape_idx)?;
    shape.validate(
        store,
        engine,
        Some(&FocusNodes::single(node.clone())),
        Some(source_shape),
        shapes_graph,
    )
}

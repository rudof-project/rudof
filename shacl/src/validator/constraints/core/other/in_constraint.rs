use crate::error::ValidationError;
use crate::ir::components::In;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, validate_with};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

/// Language tags are case-insensitive. An [`Object`] has a normalized tag, and a term of the data does
/// not.
pub(super) fn is_lang_string_in(value: Option<Object>, values: &[Object]) -> bool {
    value.is_some_and(|v| matches!(&v, Object::Literal(l) if l.lang().is_some()) && values.contains(&v))
}

impl<S: NeighsRDF + Debug> Validator<S> for In {
    fn validate(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        _: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let prefixmap = shapes_graph.prefix_map_for_messages();
        let expected = self
            .values()
            .iter()
            .map(|value| value.show_qualified(&prefixmap))
            .collect::<Vec<_>>()
            .join(", ");
        validate_with(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            |vn| {
                let values = self.values().iter().map(S::object_as_term).collect::<Vec<_>>();
                !values.contains(vn) && !is_lang_string_in(S::term_as_object(vn).ok(), self.values())
            },
            &format!("In constraint not satisfied. Expected one of [{expected}]"),
            maybe_path,
        )
    }
}

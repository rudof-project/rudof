use crate::error::ValidationError;
use crate::ir::components::SingleLine;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, validate_with};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::term::literal::Literal;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for SingleLine {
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
        let has_line_break = |node: &S::Term| {
            let lexical_form = S::term_as_literal(node).map(|literal| literal.lexical_form().to_owned());
            lexical_form.is_ok_and(|text| text.contains(['\n', '\u{B}', '\u{C}', '\r']))
        };
        validate_with(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            |node| self.single_line() && has_line_break(node),
            "The value has a line break",
            maybe_path,
        )
    }
}

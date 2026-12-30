use crate::error::ValidationError;
use crate::ir::components::Datatype;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, validate_with};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, Literal};
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for Datatype {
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
        let datatypes: Vec<_> = self.datatypes().iter().map(|d| prefixmap.qualify(d)).collect();
        validate_with(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            |vn| {
                if let Ok(lit) = S::term_as_literal(vn) {
                    match TryInto::<ConcreteLiteral>::try_into(lit.clone()) {
                        Ok(ConcreteLiteral::WrongDatatypeLiteral { .. }) | Err(_) => true,
                        Ok(_) => {
                            let datatype = lit.datatype();
                            let datatype = datatype.get_iri().unwrap();
                            !self.datatypes().iter().any(|d| d.as_str() == datatype.as_str())
                        },
                    }
                } else {
                    true
                }
            },
            &format!("Expected Datatype: {}", datatypes.join(" or ")),
            maybe_path,
        )
    }
}

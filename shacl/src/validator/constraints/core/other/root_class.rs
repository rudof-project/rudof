use crate::error::ValidationError;
use crate::ir::components::RootClass;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::core::value::class::has_superclass;
use crate::validator::constraints::{Validator, validate_with};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use itertools::Itertools;
use rudof_rdf::rdf_core::term::Term;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::HashSet;
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for RootClass {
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
        let classes: Vec<S::Term> = self.classes().iter().map(|class| class.clone().into()).collect();
        validate_with(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            |node: &S::Term| !node.is_iri() || !has_superclass(store, HashSet::from([node.clone()]), &classes),
            &format!("The value is not a subclass of {}", self.classes().iter().join(" or ")),
            maybe_path,
        )
    }
}

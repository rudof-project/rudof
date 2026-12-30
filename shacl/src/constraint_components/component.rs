use crate::types::MessageMap;
use itertools::Itertools;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use std::fmt::{Display, Formatter};
use std::sync::Arc;

/// A `sh:parameter` of a component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    /// The property that has the argument in a shape.
    pub path: IriS,
    /// The name of the variable in the queries.
    pub name: String,
    pub optional: bool,
}

/// A `SELECT` query, or an `ASK` query in the case of `sh:validator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparqlValidator {
    pub query: String,
    pub prefixes: Option<PrefixMap>,
    pub message: Option<MessageMap>,
}

/// The validators of a component.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    /// `sh:nodeValidator`
    pub node: Option<SparqlValidator>,
    /// `sh:propertyValidator`
    pub property: Option<SparqlValidator>,
    /// `sh:validator`
    pub any: Option<SparqlValidator>,
}

/// The validator for a type of shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectedValidator<'a> {
    /// Each solution of the query is a result.
    Select(&'a SparqlValidator),
    /// The query is false for the value nodes that do not conform.
    Ask(&'a SparqlValidator),
}

/// A custom constraint component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintComponent {
    pub iri: IriS,
    /// The parameters, the mandatory ones first.
    pub parameters: Vec<Parameter>,
    pub validators: Validators,
    pub message: Option<MessageMap>,
}

impl ConstraintComponent {
    /// The validator for a property shape or for a node shape. A constraint without one is ignored.
    pub fn validator(&self, is_property_shape: bool) -> Option<SelectedValidator<'_>> {
        let select = if is_property_shape {
            &self.validators.property
        } else {
            &self.validators.node
        };
        let ask = || self.validators.any.as_ref().map(SelectedValidator::Ask);
        select.as_ref().map(SelectedValidator::Select).or_else(ask)
    }
}

/// The use of a component in a shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomConstraint {
    pub component: Arc<ConstraintComponent>,
    /// The parameters that have a value, in the order of the component.
    pub arguments: Vec<(Parameter, Object)>,
}

impl Display for CustomConstraint {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let arguments = self.arguments.iter().map(|(p, value)| format!("{}: {value}", p.name));
        write!(f, "{}({})", self.component.iri, arguments.format(", "))
    }
}

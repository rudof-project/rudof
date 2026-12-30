//! The custom constraint components of SHACL 1.2, which a shapes graph declares with
//! `sh:ConstraintComponent`.
//!
//! Specification: <https://www.w3.org/TR/shacl12-sparql/#sparql-constraint-components>
//!
//! | Module | Content |
//! | --- | --- |
//! | `component` | A declared component, its validators, and a constraint that uses it |
//! | `parser` | The declarations of the shapes graph, and the parser of the constraints of each one |
//! | `writer` | The declarations and the constraints as RDF |
//!
//! The validation is in `validator::constraints`, with the one of `sh:sparql`.

mod component;
mod parser;
mod test;
mod writer;

pub use component::{ConstraintComponent, CustomConstraint, Parameter, SelectedValidator, SparqlValidator, Validators};
pub(crate) use parser::{Declared, custom_constraints, parse_constraint_components};
pub(crate) use writer::{register_component, register_constraint, register_prefixes};

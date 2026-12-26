//! rdf-config support
//!
mod model;
pub mod rdf_config_error;
pub mod rdf_config_model;

pub use crate::model::{Cardinality, Model, Object, ObjectValue, Predicate, Scalar, Subject};
pub use crate::rdf_config_error::*;
pub use crate::rdf_config_model::*;

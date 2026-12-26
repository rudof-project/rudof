use coshamo::{CoShaMoError, ShapeLabel};
use prefixmap::error::PrefixMapError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ShEx2SparqlError {
    #[error("Shape {label} not found")]
    ShapeNotFound { label: ShapeLabel },

    #[error("There are no shapes to convert to SPARQL")]
    NoShapes,

    #[error(transparent)]
    CoShaMo(#[from] CoShaMoError),

    #[error(transparent)]
    PrefixMap(#[from] PrefixMapError),

    #[error("ShEx2Sparql: Feature not implemented: {msg}")]
    NotImplemented { msg: String },
}

impl ShEx2SparqlError {
    pub fn not_implemented(msg: &str) -> ShEx2SparqlError {
        ShEx2SparqlError::NotImplemented { msg: msg.to_owned() }
    }
}

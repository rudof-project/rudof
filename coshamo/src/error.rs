use crate::ShapeLabel;
use crate::path::PathSyntaxError;
use std::fmt::{Display, Formatter};
use thiserror::Error;

#[derive(Clone, Debug, Error)]
pub enum CoShaMoError {
    /// A feature of ShEx, SHACL or DCTAP that the model, or the target language, cannot represent yet.
    #[error("Not implemented feature: {feature}")]
    NotImplemented { feature: String },

    /// The result of [`CoShaMo::shacl_obstacles`](crate::CoShaMo::shacl_obstacles), if there is any.
    #[error("The model has no conversion to SHACL: {}", show(.obstacles))]
    NotInShacl { obstacles: Vec<Obstacle> },

    /// The result of [`CoShaMo::shex_obstacles`](crate::CoShaMo::shex_obstacles), if there is any.
    #[error("The model has no conversion to ShEx: {}", show(.obstacles))]
    NotInShEx { obstacles: Vec<Obstacle> },

    /// The result of `CoShaMo::dctap_obstacles`, if there is any.
    #[error("The model has no conversion to DCTAP: {}", show(.obstacles))]
    NotInDctap { obstacles: Vec<Obstacle> },

    /// The result of `CoShaMo::rdf_config_obstacles`, if there is any.
    #[error("The model has no conversion to rdf-config: {}", show(.obstacles))]
    NotInRdfConfig { obstacles: Vec<Obstacle> },

    #[error("Cannot resolve {name}: {error}")]
    UnresolvedName { name: String, error: String },

    #[error("Invalid cardinality: {cardinality}")]
    InvalidCardinality { cardinality: String },

    #[error("Not a valid pattern: {pattern}: {error}")]
    InvalidPattern { pattern: String, error: String },

    #[error("Shape {label} is defined twice")]
    DuplicatedShape { label: String },

    #[error("Invalid CoShaMo document: {error}")]
    InvalidDocument { error: String },

    #[error("Cannot read the rdf-config document: {error}")]
    RdfConfigError { error: String },

    #[error("Cannot build the SHACL shapes graph: {error}")]
    ShaclError { error: String },
}

/// A part of a model that has no conversion to another language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obstacle {
    /// The shape that has it.
    pub shape: ShapeLabel,
    /// What it is, and why it has no conversion.
    pub reason: String,
}

impl Display for Obstacle {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} has {}", self.shape, self.reason)
    }
}

fn show(obstacles: &[Obstacle]) -> String {
    let obstacles: Vec<_> = obstacles.iter().map(ToString::to_string).collect();
    obstacles.join("; ")
}

impl From<PathSyntaxError> for CoShaMoError {
    fn from(PathSyntaxError(found): PathSyntaxError) -> Self {
        CoShaMoError::invalid_document(format!("expected a property path, found '{found}'"))
    }
}

impl CoShaMoError {
    pub(crate) fn not_implemented(feature: impl Into<String>) -> Self {
        CoShaMoError::NotImplemented {
            feature: feature.into(),
        }
    }

    pub(crate) fn invalid_document(error: impl Into<String>) -> Self {
        CoShaMoError::InvalidDocument { error: error.into() }
    }
}

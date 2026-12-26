use crate::ShapeLabel;
use std::fmt::{Display, Formatter};
use thiserror::Error;

#[derive(Clone, Debug, Error)]
pub enum CoShaMoError {
    /// A feature of ShEx or SHACL that the model, or the target language, cannot represent yet.
    #[error("Not implemented feature: {feature}")]
    NotImplemented { feature: String },

    /// The result of [`CoShaMo::shacl_obstacles`](crate::CoShaMo::shacl_obstacles), if there is any.
    #[error("The model has no conversion to SHACL: {}", show(.obstacles))]
    NotInShacl { obstacles: Vec<ShaclObstacle> },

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

    #[error("Cannot build the SHACL shapes graph: {error}")]
    ShaclError { error: String },
}

/// A part of a model that has no conversion to SHACL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaclObstacle {
    /// The shape that has it.
    pub shape: ShapeLabel,
    /// What it is, and why it has no conversion.
    pub reason: String,
}

impl Display for ShaclObstacle {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} has {}", self.shape, self.reason)
    }
}

fn show(obstacles: &[ShaclObstacle]) -> String {
    let obstacles: Vec<_> = obstacles.iter().map(ToString::to_string).collect();
    obstacles.join("; ")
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

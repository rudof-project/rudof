use coshamo::CoShaMoError;
use thiserror::Error;

#[derive(Clone, Debug, Error)]
pub enum ComparatorError {
    #[error("No shape label provided (check option to add shape label)")]
    NoShapeLabelProvided,

    #[error("Unknown schema format: {0}")]
    UnknownSchemaFormat(String),

    #[error("Unknown schema mode: {0}")]
    UnknownSchemaMode(String),

    #[error("Serializing to JSON: {error}")]
    JsonSerializationError { error: String },

    #[error("Shape not found for label {label}. Available shapes: {available_shapes}: {error}")]
    ShapeNotFound {
        label: String,
        available_shapes: String,
        error: String,
    },

    #[error(transparent)]
    CoShaMo(#[from] CoShaMoError),
}

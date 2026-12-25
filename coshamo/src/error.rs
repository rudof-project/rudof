use thiserror::Error;

#[derive(Clone, Debug, Error)]
pub enum CoShaMoError {
    /// A feature of ShEx or SHACL that the model, or the target language, cannot represent yet.
    #[error("Not implemented feature: {feature}")]
    NotImplemented { feature: String },

    #[error("Cannot resolve {name}: {error}")]
    UnresolvedName { name: String, error: String },

    #[error("Invalid cardinality: {cardinality}")]
    InvalidCardinality { cardinality: String },

    #[error("Shape {label} is defined twice")]
    DuplicatedShape { label: String },

    #[error("Invalid CoShaMo document: {error}")]
    InvalidDocument { error: String },

    #[error("Cannot build the SHACL shapes graph: {error}")]
    ShaclError { error: String },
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

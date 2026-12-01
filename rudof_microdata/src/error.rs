use thiserror::Error;

/// Errors of the microdata to RDF conversion.
#[derive(Debug, Error)]
pub enum MicrodataError {
    #[error("Invalid base IRI {base}: {error}")]
    InvalidBase { base: String, error: String },

    #[error("Invalid vocabulary registry: {0}")]
    InvalidRegistry(String),

    #[error("Item recursion: the item at {path} contains itself as a property value")]
    ItemRecursion { path: String },

    #[error("Cannot add a triple to the RDF graph: {0}")]
    Rdf(String),
}

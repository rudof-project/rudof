use thiserror::Error;

/// Errors of the RDFa to RDF conversion.
#[derive(Debug, Error)]
pub enum RdfaError {
    #[error("Invalid base IRI {base}: {error}")]
    InvalidBase { base: String, error: String },

    #[error("Cannot add a triple to the RDF graph: {0}")]
    Rdf(String),
}

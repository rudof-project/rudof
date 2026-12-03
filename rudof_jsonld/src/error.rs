use thiserror::Error;

/// Errors of the extraction of JSON-LD from HTML.
#[derive(Debug, Error)]
pub enum JsonLdError {
    #[error("Invalid base IRI {base}: {error}")]
    InvalidBase { base: String, error: String },

    /// The `loading document failed` error of JSON-LD 1.1.
    #[error("loading document failed: {0}")]
    LoadingDocumentFailed(String),

    /// The `invalid script element` error of JSON-LD 1.1.
    #[error("invalid script element: {0}")]
    InvalidScriptElement(String),

    #[error("Invalid JSON-LD: {0}")]
    InvalidJsonLd(String),

    #[error("Cannot add a triple to the RDF graph: {0}")]
    Rdf(String),
}

impl JsonLdError {
    /// The error code of JSON-LD 1.1, if the error has one.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            JsonLdError::LoadingDocumentFailed(_) => Some("loading document failed"),
            JsonLdError::InvalidScriptElement(_) => Some("invalid script element"),
            _ => None,
        }
    }
}

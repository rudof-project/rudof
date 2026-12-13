use thiserror::Error;

/// Errors of the rule operations: loading rule sets and inferring triples.
#[derive(Error, Debug)]
pub enum RulesError {
    /// `infer` needs a rule set.
    #[error("No rules loaded. Load a rule set first.")]
    NoRulesLoaded,

    #[error("Unsupported rules format '{format}'. Supported formats: {}", formats.join(", "))]
    UnsupportedRulesFormat { format: String, formats: Vec<String> },

    #[error("Failed to read the rules from '{source_name}': {error}")]
    FailedReadingRules { source_name: String, error: String },

    #[error("Failed to parse the rules from '{source_name}': {error}")]
    FailedParsingRules { source_name: String, error: String },

    /// The rule set is not well formed, not stratifiable or uses a feature that is not supported.
    #[error("Failed to compile the rules from '{source_name}': {error}")]
    FailedCompilingRules { source_name: String, error: String },

    #[error("Failed to read the data for the inference: {error}")]
    FailedReadingData { error: String },

    #[error("Inference failed: {error}")]
    FailedInference { error: String },

    #[error("The result format '{format}' is not an RDF format")]
    UnsupportedResultFormat { format: String },

    #[error("Failed to write the inferred triples: {error}")]
    FailedWritingTriples { error: String },
}

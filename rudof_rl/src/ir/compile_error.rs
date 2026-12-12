use thiserror::Error;

#[derive(Error, Debug, Clone, PartialEq)]
pub enum CompileError {
    #[error("Rule {rule} is not well formed: {reason}")]
    NotWellFormed { rule: String, reason: String },

    #[error("The rule set can not be stratified: {reason}")]
    NotStratifiable { reason: String },

    #[error("IMPORTS is not supported: {iri}")]
    ImportsNotSupported { iri: String },

    #[error("{msg}")]
    NotImplemented { msg: String },
}

impl CompileError {
    pub fn is_well_formedness_error(&self) -> bool {
        matches!(self, CompileError::NotWellFormed { .. })
    }

    pub fn is_stratification_error(&self) -> bool {
        matches!(self, CompileError::NotStratifiable { .. })
    }
}

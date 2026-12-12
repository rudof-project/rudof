use thiserror::Error;

/// A failure of the execution of a rule set.
#[derive(Debug, Error)]
pub enum RulesError {
    #[error("SHACL inference rules are not implemented yet")]
    NotImplemented,
}

use thiserror::Error;

#[derive(Error, Debug)]
pub enum EvalError {
    #[error("Error reading the base graph: {msg}")]
    BaseGraph { msg: String },

    #[error("Error writing the inference graph: {msg}")]
    Output { msg: String },

    #[error("{msg}")]
    NotImplemented { msg: String },
}

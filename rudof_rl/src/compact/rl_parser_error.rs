use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("{msg}")]
    Custom { msg: String },
}

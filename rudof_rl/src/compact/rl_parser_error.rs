use crate::compact::LocatedParseError;
use std::io;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Syntax error: {0}")]
    SyntaxError(String),

    #[error("Expected {0}")]
    Expected(String),

    #[error("{err}")]
    Located { err: Box<LocatedParseError> },

    #[error("The prefix {prefix}: is not declared")]
    UndeclaredPrefix { prefix: String },

    #[error("Invalid IRI {iri}: {msg}")]
    InvalidIri { iri: String, msg: String },

    #[error("Invalid language tag {lang}")]
    InvalidLangTag { lang: String },

    #[error("Invalid escape sequence {0}")]
    InvalidEscape(String),

    #[error("{0} is not allowed here")]
    NotAllowed(String),

    #[error("Reading {path}: {err}")]
    Io { path: String, err: io::Error },
}

impl From<LocatedParseError> for ParseError {
    fn from(err: LocatedParseError) -> Self {
        ParseError::Located { err: Box::new(err) }
    }
}

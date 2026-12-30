use oxrdf::TryFromTermError;
use shacl::error::{IRError, ShaclParserError};
use sparql_service::RdfDataError;
use std::io;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TestSuiteError {
    #[error("Error compiling shapes: {0}")]
    TestShapesCompilation(String),

    #[error(transparent)]
    InputOutput(#[from] io::Error),

    #[error(transparent)]
    RdfData(#[from] Box<RdfDataError>),

    // TODO - Maybe remove TestShapesCompilation variant?
    #[error(transparent)]
    CompilingShapes(#[from] Box<IRError>),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error(transparent)]
    ParsingShape(#[from] Box<ShaclParserError>),

    #[error(transparent)]
    TryFromTerm(#[from] Box<TryFromTermError>),

    #[error("Error parsing ignored.toml: {0}")]
    IgnoredTomlRead(toml::de::Error),

    #[error("Error writing ignored.toml: {0}")]
    IgnoredTomlWrite(toml::ser::Error),

    #[error("Error reading the configuration file {}: {error}", path.display())]
    Config { path: PathBuf, error: String },

    #[error("Error reading the test suite in {}: {error}. Run: git submodule update --init --recursive", path.display())]
    SuiteNotFound { path: PathBuf, error: String },

    #[error("The test suite has no test or folder {0:?}")]
    UnknownEntry(String),

    #[error("The test suite has no conformance criterion {criterion:?}. It has: {known}")]
    UnknownCriterion { criterion: String, known: String },

    #[error("Error writing the EARL report: {0}")]
    Report(String),
}

impl From<RdfDataError> for TestSuiteError {
    fn from(value: RdfDataError) -> Self {
        Self::RdfData(Box::new(value))
    }
}

impl From<IRError> for TestSuiteError {
    fn from(value: IRError) -> Self {
        Self::CompilingShapes(Box::new(value))
    }
}

impl From<ShaclParserError> for TestSuiteError {
    fn from(value: ShaclParserError) -> Self {
        Self::ParsingShape(Box::new(value))
    }
}

impl From<TryFromTermError> for TestSuiteError {
    fn from(value: TryFromTermError) -> Self {
        Self::TryFromTerm(Box::new(value))
    }
}

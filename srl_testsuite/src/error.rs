use std::io;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TestSuiteError {
    #[error(transparent)]
    InputOutput(#[from] io::Error),

    #[error("Error reading the manifest {}: {error}", path.display())]
    Manifest { path: PathBuf, error: String },

    #[error("Error reading the configuration file {}: {error}", path.display())]
    Config { path: PathBuf, error: String },

    #[error("Error reading the test suite in {}: {error}. Run: git submodule update --init --recursive", path.display())]
    SuiteNotFound { path: PathBuf, error: String },

    #[error("The test suite has no test or folder {0:?}")]
    UnknownEntry(String),

    #[error("Error writing the EARL report: {0}")]
    Report(String),
}

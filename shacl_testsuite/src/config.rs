use crate::TestSuiteError;
use crate::runner::Engine;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

/// The default values of the command line options
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The root folder of the test suite
    pub suite: PathBuf,
    /// The engine that validates the data
    pub engine: Engine,
    /// The tests that the runner does not execute
    pub excluded_entries: Vec<String>,
    /// If it is set, the runner executes only these tests
    pub single_entries: Option<Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            suite: PathBuf::from("shacl/tests/data-shapes/shacl12-test-suite"),
            engine: Engine::default(),
            excluded_entries: Vec::new(),
            single_entries: None,
        }
    }
}

impl Config {
    pub fn from_file(path: &Path) -> Result<Self, TestSuiteError> {
        let read = |error: String| TestSuiteError::Config {
            path: path.to_path_buf(),
            error,
        };
        let text = fs::read_to_string(path).map_err(|e| read(e.to_string()))?;
        toml::from_str(&text).map_err(|e| read(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::Config;
    use std::path::Path;

    #[test]
    fn the_configuration_file_has_the_default_values() {
        let file = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config.toml"));
        assert_eq!(Config::from_file(file).unwrap(), Config::default());
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        assert!(toml::from_str::<Config>("excluded = []").is_err());
    }
}

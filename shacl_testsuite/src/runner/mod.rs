mod infer;
mod node_expr;
mod order;
mod validate;

use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, TestKind};
use clap::ValueEnum;
use serde::Deserialize;
use shacl::validator::ShaclValidationMode;
use std::fmt::{self, Display, Formatter};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The engine that validates the data of a `sht:Validate` test
#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    /// The Rust engine, the default one of rudof
    #[default]
    Native,
    /// The engine that uses SPARQL queries
    Sparql,
    /// A test passes only if it passes with the two engines
    Both,
}

impl Engine {
    fn modes(self) -> &'static [ShaclValidationMode] {
        match self {
            Self::Native => &[ShaclValidationMode::Native],
            Self::Sparql => &[ShaclValidationMode::Sparql],
            Self::Both => &[ShaclValidationMode::Native, ShaclValidationMode::Sparql],
        }
    }
}

impl Display for Engine {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Native => "native",
            Self::Sparql => "sparql",
            Self::Both => "both",
        })
    }
}

/// The maximum number of characters of a short reason
const MAX_REASON: usize = 400;

/// What a test produced
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    Passed,
    /// The reason. The first line is a summary
    Failed(String),
    /// The test did not run
    Untested(String),
}

impl TestOutcome {
    /// The reason of a failed or untested test, in one line
    pub fn short_reason(&self) -> Option<String> {
        let (Self::Failed(reason) | Self::Untested(reason)) = self else {
            return None;
        };
        let line = reason.lines().next().unwrap_or_default();
        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= MAX_REASON {
            return Some(line.to_owned());
        }
        // The start has the kind of the failure and the end has its cause
        let start: String = chars[..MAX_REASON / 2].iter().collect();
        let end: String = chars[chars.len() - MAX_REASON / 2..].iter().collect();
        Some(format!("{start} … {end}"))
    }
}

impl From<Option<String>> for TestOutcome {
    fn from(failure: Option<String>) -> Self {
        failure.map_or(Self::Passed, Self::Failed)
    }
}

/// The message of an error, which can have a query of several lines before the cause
fn one_line(error: impl Display) -> String {
    let message = error.to_string();
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Runs one test
pub fn run_entry(entry: &ManifestTestEntry, engine: Engine) -> TestOutcome {
    let run = || -> Result<TestOutcome, TestSuiteError> {
        match &entry.kind {
            TestKind::Validate => validate::run(entry, engine).map(TestOutcome::from),
            TestKind::EvalNodeExpr => node_expr::run(entry).map(TestOutcome::from),
            TestKind::Infer => infer::run(entry).map(TestOutcome::from),
            TestKind::EvalOrder => order::run(entry).map(TestOutcome::from),
            TestKind::Other(kind) => Ok(TestOutcome::Untested(format!(
                "rudof does not support the tests of type sht:{kind}"
            ))),
        }
    };
    // A panic in one test must not stop the others
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(outcome)) => outcome,
        Ok(Err(error)) => TestOutcome::Failed(one_line(error)),
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()));
            TestOutcome::Failed(format!("panic: {}", message.unwrap_or_default()))
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{TestOutcome, one_line};

    #[test]
    fn an_error_is_one_line() {
        // The cause of an error in a query is after the lines of the query
        assert_eq!(
            one_line("Running query \n  SELECT *\n error: cause"),
            "Running query SELECT * error: cause"
        );
    }

    #[test]
    fn the_short_reason_is_one_line_with_a_limit() {
        let reason = |text: String| TestOutcome::Failed(text).short_reason().unwrap_or_default();
        assert_eq!(reason("one\ntwo".to_owned()), "one");
        // The limit counts characters, not bytes
        let long = format!("{}{}{}", "é".repeat(200), "x".repeat(100), "ñ".repeat(200));
        assert_eq!(reason(long), format!("{} … {}", "é".repeat(200), "ñ".repeat(200)));
    }
}

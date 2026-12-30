use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, TestInstance, ValidateManifest};
use crate::runner::{Engine, one_line};
use rudof_iri::IriS;
use shacl::error::IRError;
use shacl::validator::processor::{DataValidation, ShaclProcessor};
use shacl::validator::report::{ValidationReport, ValidationResult};
use shacl::validator::{ShaclConfig, ShaclValidationMode};
use sparql_service::RdfData;
use std::fmt::Write;

/// Runs a `sht:Validate` test. The result is the reason of the failure.
pub(super) fn run(entry: &ManifestTestEntry, engine: Engine) -> Result<Option<String>, TestSuiteError> {
    let test = ValidateManifest::new(&entry.path)?.test_at(entry.index)?;
    for mode in engine.modes() {
        if let Some(message) = mismatch(&test, mode) {
            let engine = match mode {
                ShaclValidationMode::Native => Engine::Native,
                ShaclValidationMode::Sparql => Engine::Sparql,
            };
            return Ok(Some(format!("{engine} engine: {message}")));
        }
    }
    Ok(None)
}

fn mismatch(test: &TestInstance<RdfData>, mode: &ShaclValidationMode) -> Option<String> {
    match (&test.report, validate(test, mode)) {
        // A failure in any step is the expected outcome
        (None, Err(_)) => None,
        (None, Ok(report)) => Some(format!(
            "expected a failure, got a report\n{}",
            show("Actual results", report.results().iter())
        )),
        (Some(_), Err(e)) => Some(format!("expected a report, got a failure: {}", one_line(e))),
        (Some(expected), Ok(actual)) => {
            let (expected, actual) = (expected.clone().without_details(), actual.without_details());
            (actual != expected).then(|| difference(&expected, &actual))
        },
    }
}

/// The results that are only in one of the reports
fn difference(expected: &ValidationReport, actual: &ValidationReport) -> String {
    let mut missing: Vec<_> = expected.results().iter().collect();
    let mut unexpected = Vec::new();
    for result in actual.results() {
        match missing.iter().position(|r| *r == result) {
            Some(i) => {
                missing.remove(i);
            },
            None => unexpected.push(result),
        }
    }
    let count = |n: usize, kind: &str| format!("{n} {kind} result{}", if n == 1 { "" } else { "s" });
    let mut out = format!(
        "{}, {}",
        count(missing.len(), "missing"),
        count(unexpected.len(), "unexpected")
    );
    if expected.conforms() != actual.conforms() {
        let _ = write!(out, ", sh:conforms is {}", actual.conforms());
    }
    out.push('\n');
    out.push_str(&show("Missing results", missing.into_iter()));
    out.push_str(&show("Unexpected results", unexpected.into_iter()));
    out.trim_end().to_owned()
}

fn show<'a>(title: &str, results: impl Iterator<Item = &'a ValidationResult>) -> String {
    let mut out = String::new();
    for r in results {
        if out.is_empty() {
            let _ = writeln!(out, "{title}:");
        }
        let _ = writeln!(out, "- focus node: {}", r.focus_node());
        let _ = writeln!(out, "  component: {}", r.constraint_component());
        if let Some(path) = r.path() {
            let _ = writeln!(out, "  path: {path}");
        }
        if let Some(value) = r.value() {
            let _ = writeln!(out, "  value: {value}");
        }
        let _ = writeln!(out, "  severity: {}", IriS::from(r.severity()));
        if let Some(source) = r.source() {
            let _ = writeln!(out, "  source shape: {source}");
        }
    }
    out
}

/// Runs the rules that `sh:entailment` selects on the data graph, and validates the result
fn validate(test: &TestInstance<RdfData>, mode: &ShaclValidationMode) -> Result<ValidationReport, TestSuiteError> {
    let test_shapes = test
        .shapes
        .clone()
        .try_into()
        .map_err(|e: IRError| TestSuiteError::TestShapesCompilation(e.to_string()))?;
    let mut data = test.data.clone();
    shacl::rules::entail(&test_shapes, &mut data).map_err(|e| TestSuiteError::Validation(e.to_string()))?;
    let mut validator: DataValidation = data.into();
    // A test expects the failure of the processors that do not permit SERVICE
    let config = ShaclConfig::default().with_allow_service(false);
    validator
        .validate(&test_shapes, mode, &config)
        .map_err(|e| TestSuiteError::Validation(e.to_string()))
}

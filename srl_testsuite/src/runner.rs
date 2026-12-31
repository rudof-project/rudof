use crate::manifest::{ManifestTestEntry, TestKind, read_turtle};
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rl::ast::RuleSet;
use rudof_rl::{CompileError, ParseError, RuleSetIR, RuleSetParser};
use std::fmt::Display;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};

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
        Some(match line.char_indices().nth(MAX_REASON) {
            Some((end, _)) => format!("{} …", &line[..end]),
            None => line.to_owned(),
        })
    }
}

/// The message of an error, which can have several lines
fn one_line(error: impl Display) -> String {
    let message = error.to_string();
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Runs one test
pub fn run_entry(entry: &ManifestTestEntry) -> TestOutcome {
    if let TestKind::Other(kind) = &entry.kind {
        return TestOutcome::Untested(format!("rudof does not support the tests of type {kind}"));
    }
    // A panic in one test must not stop the others
    match catch_unwind(AssertUnwindSafe(|| execute(entry))) {
        Ok(Ok(())) => TestOutcome::Passed,
        Ok(Err(reason)) => TestOutcome::Failed(reason),
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()));
            TestOutcome::Failed(format!("panic: {}", message.unwrap_or_default()))
        },
    }
}

/// The error is the reason of the failure
fn execute(entry: &ManifestTestEntry) -> Result<(), String> {
    let rules = &entry.rules;
    let text = fs::read_to_string(&rules.path).map_err(|e| format!("{}: {e}", rules.path.display()))?;
    let parsed = RuleSetParser::parse(&text, Some(&rules.iri));

    match entry.kind {
        TestKind::PositiveSyntax => accepted(parsed.map(drop)),
        TestKind::NegativeSyntax => match parsed {
            Ok(_) => Err("accepted a rule set with a syntax error".to_owned()),
            Err(_) => Ok(()),
        },
        TestKind::PositiveWellFormedness => accepted(RuleSetIR::check_well_formed(&rule_set(parsed)?)),
        TestKind::NegativeWellFormedness => rejected(
            RuleSetIR::check_well_formed(&rule_set(parsed)?),
            CompileError::is_well_formedness_error,
            "accepted a rule set that is not well formed",
        ),
        TestKind::PositiveStratification => accepted(RuleSetIR::compile(&rule_set(parsed)?).map(drop)),
        TestKind::NegativeStratification => rejected(
            RuleSetIR::compile(&rule_set(parsed)?).map(drop),
            CompileError::is_stratification_error,
            "stratified a rule set that has no stratification",
        ),
        TestKind::Eval => evaluate(entry, &rule_set(parsed)?),
        TestKind::Other(_) => Ok(()),
    }
}

/// The rule set of a test that is not about the syntax
fn rule_set(parsed: Result<RuleSet, ParseError>) -> Result<RuleSet, String> {
    parsed.map_err(|e| format!("syntax error: {}", one_line(e)))
}

fn accepted<E: Display>(result: Result<(), E>) -> Result<(), String> {
    result.map_err(|e| format!("rejected: {}", one_line(e)))
}

fn rejected(
    result: Result<(), CompileError>,
    is_expected: fn(&CompileError) -> bool,
    accepted: &str,
) -> Result<(), String> {
    match result {
        Ok(()) => Err(accepted.to_owned()),
        Err(e) if is_expected(&e) => Ok(()),
        Err(e) => Err(format!("rejected for a different reason: {}", one_line(e))),
    }
}

fn evaluate(entry: &ManifestTestEntry, rule_set: &RuleSet) -> Result<(), String> {
    let graph = |file: &Option<_>| file.as_ref().map_or_else(|| Ok(OxigraphInMemory::new()), read_turtle);
    let data = graph(&entry.data)?;
    let expected = graph(&entry.result)?;

    let ir = RuleSetIR::compile(rule_set).map_err(|e| format!("compile error: {}", one_line(e)))?;
    let inferred = ir
        .infer(&data)
        .map_err(|e| format!("evaluation error: {}", one_line(e)))?;
    let actual: OxigraphInMemory = inferred.to_graph().map_err(one_line)?;
    if actual.is_isomorphic(&expected) {
        return Ok(());
    }
    Err(format!(
        "the inference graph is not the expected one\n--- Expected ---\n{}\n--- Actual ---\n{}",
        show(&expected),
        show(&actual)
    ))
}

/// The triples of `graph`, one per line, sorted
fn show(graph: &OxigraphInMemory) -> String {
    let mut out = Vec::new();
    if let Err(e) = graph.serialize(&RDFFormat::NTriples, &mut out) {
        return e.to_string();
    }
    let text = String::from_utf8_lossy(&out);
    let mut lines: Vec<_> = text.lines().collect();
    lines.sort_unstable();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::TestOutcome;

    #[test]
    fn the_short_reason_is_one_line_with_a_limit() {
        let reason = |text: String| TestOutcome::Failed(text).short_reason().unwrap();
        assert_eq!(reason("one\ntwo".to_owned()), "one");
        // The limit counts characters, not bytes
        assert_eq!(reason("é".repeat(401)), format!("{} …", "é".repeat(400)));
        assert_eq!(TestOutcome::Passed.short_reason(), None);
    }
}

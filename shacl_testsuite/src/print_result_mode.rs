use crate::TestSuiteError;
use crate::earl::{ReportInfo, earl_report};
use crate::manifest::criterion_rank;
use crate::run_result::{EntryResult, SuiteRunResult};
use crate::runner::TestOutcome;
use clap::ValueEnum;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;

/// How to show the results of a run
#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug, Default)]
pub enum PrintResultMode {
    /// The number of tests with each result, in one line
    Basic,
    /// A table with the results of each conformance criterion, as in the W3C page
    #[default]
    Summary,
    /// The names of the failed tests
    FailedSimple,
    /// The failed tests, with a short reason
    Failed,
    /// The failed tests, or the tests of --entry, with the complete difference and the test file
    Detail,
    /// The names of the passed tests
    Passed,
    /// The tests that did not run, with the reason
    Untested,
    /// The result of every test
    All,
    /// The EARL report for the W3C, in Turtle
    Earl,
    /// The EARL report with only the failed tests
    EarlFailed,
}

impl PrintResultMode {
    /// `true` if the output is an RDF file
    pub fn is_earl(self) -> bool {
        matches!(self, Self::Earl | Self::EarlFailed)
    }

    pub fn render(self, result: &SuiteRunResult) -> Result<String, TestSuiteError> {
        if self.is_earl() {
            return earl_report(result, &ReportInfo::for_run(result)?, self == Self::EarlFailed);
        }
        let mut out = String::new();
        match self {
            Self::Basic | Self::Earl | Self::EarlFailed => {},
            Self::Summary => summary(result, &mut out),
            Self::FailedSimple => list(result, "Failed", is_failed, false, &mut out),
            Self::Failed => list(result, "Failed", is_failed, true, &mut out),
            Self::Passed => list(result, "Passed", is_passed, false, &mut out),
            Self::Untested => list(result, "Untested", is_untested, true, &mut out),
            Self::All => {
                list(result, "Passed", is_passed, false, &mut out);
                list(result, "Failed", is_failed, true, &mut out);
                list(result, "Untested", is_untested, true, &mut out);
            },
            Self::Detail => {
                for item in &result.results {
                    if result.selected_by_name || is_failed(&item.outcome) {
                        detail(item, &mut out)?;
                    }
                }
            },
        }
        let _ = writeln!(out, "{}", result.totals());
        Ok(out)
    }
}

fn is_passed(outcome: &TestOutcome) -> bool {
    matches!(outcome, TestOutcome::Passed)
}

fn is_failed(outcome: &TestOutcome) -> bool {
    matches!(outcome, TestOutcome::Failed(_))
}

fn is_untested(outcome: &TestOutcome) -> bool {
    matches!(outcome, TestOutcome::Untested(_))
}

fn list(result: &SuiteRunResult, title: &str, wanted: fn(&TestOutcome) -> bool, reasons: bool, out: &mut String) {
    let _ = writeln!(out, "--- {title} ---");
    for item in result.results.iter().filter(|r| wanted(&r.outcome)) {
        let _ = match item.outcome.short_reason() {
            Some(reason) if reasons => writeln!(out, "{}: {reason}", item.entry.key()),
            _ => writeln!(out, "{}", item.entry.key()),
        };
    }
}

fn summary(result: &SuiteRunResult, out: &mut String) {
    // The rank keeps the order of the W3C page
    let mut rows: BTreeMap<(usize, &str), [usize; 4]> = BTreeMap::new();
    for item in &result.results {
        for criterion in &item.entry.criteria {
            let row = rows.entry((criterion_rank(criterion), criterion)).or_default();
            row[0] += 1;
            match item.outcome {
                TestOutcome::Passed => row[1] += 1,
                TestOutcome::Failed(_) => row[2] += 1,
                TestOutcome::Untested(_) => row[3] += 1,
            }
        }
    }
    let title = "Criterion";
    let width = rows
        .keys()
        .map(|(_, c)| c.len())
        .chain([title.len()])
        .max()
        .unwrap_or(0);
    let _ = writeln!(out, "{title:width$}  Tests  Passed  Failed  Untested");
    for ((_, criterion), [tests, passed, failed, untested]) in rows {
        let percent = 100 * passed / tests;
        let _ = writeln!(
            out,
            "{criterion:width$}  {tests:5}  {passed:6}  {failed:6}  {untested:8}  {percent:3}%"
        );
    }
}

fn detail(item: &EntryResult, out: &mut String) -> Result<(), TestSuiteError> {
    let entry = &item.entry;
    let result = match &item.outcome {
        TestOutcome::Passed => "passed",
        TestOutcome::Failed(_) => "failed",
        TestOutcome::Untested(_) => "untested",
    };
    let _ = writeln!(out, "=== {} ===", entry.key());
    if let Some(label) = &entry.label {
        let _ = writeln!(out, "Label:    {label}");
    }
    let _ = writeln!(out, "Type:     sht:{}", entry.kind);
    let _ = writeln!(out, "Criteria: {}", entry.criteria.join(", "));
    if let Some(status) = &entry.status {
        let _ = writeln!(out, "Status:   {status}");
    }
    let _ = writeln!(out, "File:     {}", entry.path.display());
    let _ = writeln!(out, "Result:   {result}");
    if let TestOutcome::Failed(message) | TestOutcome::Untested(message) = &item.outcome {
        let _ = writeln!(out, "\n{}", message.trim_end());
    }
    let _ = writeln!(
        out,
        "\n--- Test file ---\n{}\n",
        fs::read_to_string(&entry.path)?.trim_end()
    );
    Ok(())
}

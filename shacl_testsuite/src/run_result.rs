use crate::manifest::ManifestTestEntry;
use crate::runner::{Engine, TestOutcome};

/// The result of one test
#[derive(Debug)]
pub struct EntryResult {
    pub entry: ManifestTestEntry,
    pub outcome: TestOutcome,
}

/// The results of a run, sorted by test
#[derive(Debug)]
pub struct SuiteRunResult {
    /// The name of the folder of the suite, for example `shacl12-test-suite`
    pub suite_name: String,
    /// The commit of the W3C repository that has the suite
    pub suite_commit: Option<String>,
    pub engine: Engine,
    /// `true` if the options of the run named the tests
    pub selected_by_name: bool,
    pub results: Vec<EntryResult>,
}

impl SuiteRunResult {
    pub fn passed(&self) -> usize {
        self.count(|o| matches!(o, TestOutcome::Passed))
    }

    pub fn failed(&self) -> usize {
        self.count(|o| matches!(o, TestOutcome::Failed(_)))
    }

    pub fn untested(&self) -> usize {
        self.count(|o| matches!(o, TestOutcome::Untested(_)))
    }

    /// The number of tests with each outcome, in one line
    pub fn totals(&self) -> String {
        format!(
            "Passed: {}, Failed: {}, Untested: {}, Total: {}",
            self.passed(),
            self.failed(),
            self.untested(),
            self.results.len()
        )
    }

    fn count(&self, wanted: impl Fn(&TestOutcome) -> bool) -> usize {
        self.results.iter().filter(|r| wanted(&r.outcome)).count()
    }
}

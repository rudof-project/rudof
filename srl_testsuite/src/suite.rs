use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, read_entries};
use crate::run_mode::RunMode;
use crate::run_result::{EntryResult, SuiteRunResult};
use crate::runner::{TestOutcome, run_entry};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Which tests to run, and how
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub run_mode: RunMode,
    /// The names of the tests to run. The default is all the tests.
    /// See [`ManifestTestEntry::matches`]
    pub entries: Option<Vec<String>>,
    /// The names of the tests that do not run
    pub excluded: Vec<String>,
}

/// The tests of the W3C test suite
pub struct TestSuite {
    root: PathBuf,
    entries: Vec<ManifestTestEntry>,
}

impl TestSuite {
    /// Reads all the tests of the suite in the folder `root`, which has the file `manifest-sparql-rl.ttl`
    pub fn load(root: &Path) -> Result<Self, TestSuiteError> {
        let root = root.canonicalize().map_err(|e| TestSuiteError::SuiteNotFound {
            path: root.to_path_buf(),
            error: e.to_string(),
        })?;
        let entries = read_entries(&root)?;
        Ok(Self { root, entries })
    }

    pub fn entries(&self) -> &[ManifestTestEntry] {
        &self.entries
    }

    pub fn run(&self, options: &RunOptions) -> Result<SuiteRunResult, TestSuiteError> {
        let mut results = Vec::new();
        for entry in self.select(options)? {
            let outcome = if options.excluded.iter().any(|name| entry.matches(name)) {
                TestOutcome::Untested("excluded by the configuration".to_owned())
            } else {
                self.publishable(run_entry(entry))
            };
            let failed = matches!(outcome, TestOutcome::Failed(_));
            results.push(EntryResult {
                entry: entry.clone(),
                outcome,
            });
            if failed && options.run_mode == RunMode::FailFirstError {
                break;
            }
        }
        Ok(SuiteRunResult {
            suite_commit: w3c_commit(&self.root),
            selected_by_name: options.entries.is_some(),
            results,
        })
    }

    fn select(&self, options: &RunOptions) -> Result<Vec<&ManifestTestEntry>, TestSuiteError> {
        if let Some(name) = options
            .entries
            .iter()
            .flatten()
            .find(|name| !self.entries.iter().any(|e| e.matches(name)))
        {
            return Err(TestSuiteError::UnknownEntry(name.clone()));
        }
        let selected = |e: &ManifestTestEntry| options.entries.as_ref().is_none_or(|n| n.iter().any(|n| e.matches(n)));
        Ok(self.entries.iter().filter(|e| selected(e)).collect())
    }

    /// The reports are public, so the messages must not have the folders of the local computer
    fn publishable(&self, outcome: TestOutcome) -> TestOutcome {
        match outcome {
            TestOutcome::Failed(message) => {
                // The empty component adds the separator at the end
                let root = self.root.join("");
                TestOutcome::Failed(message.replace(&*root.to_string_lossy(), ""))
            },
            other => other,
        }
    }
}

/// The commit of the suite, if `root` is in a clone of the W3C repository
fn w3c_commit(root: &Path) -> Option<String> {
    let remote = git(root, &["config", "--get", "remote.origin.url"])?;
    let is_w3c = remote.contains("w3c/data-shapes");
    is_w3c.then(|| git(root, &["rev-parse", "HEAD"]))?
}

/// Runs git in `folder` and gives its output, or `None` if it fails
pub(crate) fn git(folder: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").arg("-C").arg(folder).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

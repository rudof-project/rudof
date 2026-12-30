use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, ManifestWalker};
use crate::run_mode::RunMode;
use crate::run_result::{EntryResult, SuiteRunResult};
use crate::runner::{Engine, TestOutcome, run_entry};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Which tests to run, and how
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub run_mode: RunMode,
    pub engine: Engine,
    /// The names of the tests to run. The default is all the tests.
    /// See [`ManifestTestEntry::matches`]
    pub entries: Option<Vec<String>>,
    /// Run only the tests of these conformance criteria, for example `Core`
    pub criteria: Option<Vec<String>>,
    /// The names of the tests that do not run
    pub excluded: Vec<String>,
}

/// The tests of a W3C test suite
pub struct TestSuite {
    root: PathBuf,
    entries: Vec<ManifestTestEntry>,
}

impl TestSuite {
    /// Reads all the tests of the suite in the folder `root`, which has the file `tests/manifest.ttl`
    pub fn load(root: &Path) -> Result<Self, TestSuiteError> {
        let root = root.canonicalize().map_err(|e| TestSuiteError::SuiteNotFound {
            path: root.to_path_buf(),
            error: e.to_string(),
        })?;
        let mut entries = ManifestWalker::new(&root).entries()?;
        entries.sort_by(|a, b| a.key().cmp(b.key()));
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
                self.publishable(run_entry(entry, options.engine))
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
            suite_name: self
                .root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            suite_commit: w3c_commit(&self.root),
            engine: options.engine,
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
        let known: BTreeSet<_> = self.entries.iter().flat_map(|e| &e.criteria).collect();
        if let Some(criterion) = options.criteria.iter().flatten().find(|c| !known.contains(c)) {
            let known: Vec<_> = known.into_iter().map(String::as_str).collect();
            return Err(TestSuiteError::UnknownCriterion {
                criterion: criterion.clone(),
                known: known.join(", "),
            });
        }
        let by_name = |e: &ManifestTestEntry| options.entries.as_ref().is_none_or(|n| n.iter().any(|n| e.matches(n)));
        let by_criterion = |e: &ManifestTestEntry| {
            let wanted = options.criteria.as_ref();
            wanted.is_none_or(|w| w.iter().any(|c| e.criteria.contains(c)))
        };
        Ok(self.entries.iter().filter(|e| by_name(e) && by_criterion(e)).collect())
    }

    /// The reports are public, so the messages must not have the folders of the local computer
    fn publishable(&self, outcome: TestOutcome) -> TestOutcome {
        match outcome {
            TestOutcome::Failed(message) => {
                let root = format!("{}/", self.root.join("tests").display());
                let message = message.replace(&format!("file:/{root}"), "").replace(&root, "");
                TestOutcome::Failed(stable_labels(&message))
            },
            other => other,
        }
    }
}

/// Replaces the generated labels of blank nodes, which are different in each run, with `_:b1`,
/// `_:b2`, etc.
fn stable_labels(message: &str) -> String {
    // The generator writes a random number of 128 bits in hexadecimal
    const MIN_GENERATED: usize = 24;
    let mut labels: Vec<&str> = Vec::new();
    let mut parts = message.split("_:");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(part.len());
        let (label, rest) = part.split_at(end);
        if label.len() < MIN_GENERATED || rest.starts_with(|c: char| c.is_alphanumeric()) {
            out.push_str("_:");
            out.push_str(part);
            continue;
        }
        let position = labels.iter().position(|l| *l == label).unwrap_or_else(|| {
            labels.push(label);
            labels.len() - 1
        });
        out.push_str(&format!("_:b{}{rest}", position + 1));
    }
    out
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

#[cfg(test)]
mod tests {
    use super::stable_labels;

    #[test]
    fn generated_blank_node_labels_get_stable_names() {
        let message = "_:fde30dcc35a550bcbfab507fbbbf04b5 and _:label, \
                       _:c03fc75d7742141714c7deb51bb5028d, _:fde30dcc35a550bcbfab507fbbbf04b5";
        assert_eq!(stable_labels(message), "_:b1 and _:label, _:b2, _:b1");
        // A label can start with zeros that the generator does not write
        assert_eq!(stable_labels("<_:a1b2c3d4e5f60718293a4b5c6d7e8f>"), "<_:b1>");
    }
}

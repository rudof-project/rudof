//! Runs every approved entry of the vendored W3C SHACL test suites and of the rudof test
//! suite in `tests/rudof-test-suite`: `sht:Validate`,
//! `sht:EvalNodeExpr`, `sht:EvalOrder` and `sht:Infer`.
//!
//! You can run a given test by name:
//! ```sh
//! cargo test -p shacl --test shacl_testsuite -- disjoint-001
//! ```
//!
//! Also you can use the `--ignored` flag to list the ignored tests by the `ignored.toml` file.
//! To refresh this file after fixing or regressing a batch of tests, run:
//!
//! ```sh
//! cargo test -p shacl --test shacl_testsuite -- --bless
//! ```

#[cfg(not(target_family = "wasm"))]
mod run {
    use libtest_mimic::{Arguments, Failed, Trial};
    use shacl_testsuite::TestSuiteError;
    use shacl_testsuite::ignored::{IgnoredEntry, IgnoredList};
    use shacl_testsuite::manifest::{ManifestTestEntry, ManifestWalker, TestKind};
    use shacl_testsuite::runner::{Engine, TestOutcome, run_entry};
    use std::path::Path;

    const IGNORED_TOML: &str = "tests/ignored.toml";

    struct Entry {
        /// `<suite>::<test IRI>`, e.g. `data-shapes::urn:x-shacl-test:/core/node/disjoint-001`
        name: String,
        test: ManifestTestEntry,
    }

    fn suite_entries(suite: &str, root: &str) -> Result<Vec<Entry>, TestSuiteError> {
        let entries = ManifestWalker::new(root).entries()?;
        Ok(entries
            .into_iter()
            .filter(|e| e.is_approved() && !matches!(e.kind, TestKind::Other(_)))
            .map(|test| Entry {
                name: format!("{suite}::{}", test.entry),
                test,
            })
            .collect())
    }

    fn all_entries() -> Result<Vec<Entry>, TestSuiteError> {
        let mut out = suite_entries("data-shapes", "tests/data-shapes/data-shapes-test-suite")?;
        out.extend(suite_entries("shacl12", "tests/data-shapes/shacl12-test-suite")?);
        out.extend(suite_entries("rudof", "tests/rudof-test-suite")?);
        Ok(out)
    }

    fn run(entry: &Entry) -> Result<(), String> {
        match run_entry(&entry.test, Engine::Both) {
            TestOutcome::Passed => Ok(()),
            TestOutcome::Failed(reason) | TestOutcome::Untested(reason) => Err(reason),
        }
    }

    /// Re-runs every entry and rewrites `tests/ignored.toml`
    fn bless(entries: &[Entry]) -> Result<(), TestSuiteError> {
        let path = Path::new(IGNORED_TOML);
        let previous = IgnoredList::load(path)?;

        let mut ignored = Vec::new();
        let (mut added, mut removed) = (0_usize, 0_usize);

        for entry in entries {
            let was_ignored = previous.is_ignored(&entry.name);
            if run(entry).is_ok() {
                removed += usize::from(was_ignored);
                continue;
            }
            added += usize::from(!was_ignored);
            ignored.push(IgnoredEntry {
                test: entry.name.clone(),
                reason: previous.reason_for(&entry.name).map(str::to_owned),
                issue: None,
            });
        }

        IgnoredList { ignored }.save(path)?;
        eprintln!("tests/ignored.toml updated: {added} added, {removed} removed");
        Ok(())
    }

    pub fn main() -> Result<(), TestSuiteError> {
        let mut raw_args: Vec<String> = std::env::args().collect();
        let bless_requested = raw_args.iter().any(|a| a == "--bless");
        raw_args.retain(|a| a != "--bless");

        let entries = all_entries()?;

        if bless_requested {
            return bless(&entries);
        }

        let args = Arguments::from_iter(raw_args.into_iter().skip(1));
        let ignored = IgnoredList::load(Path::new(IGNORED_TOML))?;

        let trials = entries
            .into_iter()
            .map(|entry| {
                let is_known = ignored.is_ignored(&entry.name);
                Trial::test(entry.name.clone(), move || match (is_known, run(&entry)) {
                    (true, Ok(())) => Err(Failed::from(
                        "listed in tests/ignored.toml as failing but it now passes; remove the entry",
                    )),
                    (false, Err(message)) => Err(Failed::from(message)),
                    (true, Err(_)) | (false, Ok(())) => Ok(()),
                })
            })
            .collect();

        libtest_mimic::run(&args, trials).exit();
    }
}

fn main() {
    #[cfg(not(target_family = "wasm"))]
    run::main().unwrap();
}

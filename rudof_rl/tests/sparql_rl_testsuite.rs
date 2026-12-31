//! Runs the W3C SPARQL 1.2 RL test suite.
//!
//! The suite is the `rudof_rl/tests/data-shapes` git submodule:
//!
//! ```sh
//! git submodule update --init rudof_rl/tests/data-shapes
//! cargo test -p rudof_rl --test sparql_rl_testsuite
//! ```
//!
//! You can run the tests whose names contain a string:
//!
//! ```sh
//! cargo test -p rudof_rl --test sparql_rl_testsuite -- eval::
//! ```
//!
//! `tests/known_failures.txt` lists the tests that do not pass yet. A test in
//! the list passes the run when it fails, and fails the run when it passes, so
//! the list always shows the progress. To rewrite the list after a change, run:
//!
//! ```sh
//! cargo test -p rudof_rl --test sparql_rl_testsuite -- --bless
//! ```

#[cfg(not(target_family = "wasm"))]
mod run {
    use libtest_mimic::{Arguments, Failed, Trial};
    use srl_testsuite::manifest::{ManifestTestEntry, read_entries};
    use srl_testsuite::runner::{TestOutcome, run_entry};
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    const SUITE: &str = "tests/data-shapes/shacl12-test-suite/tests/sparql-rl";
    const KNOWN_FAILURES: &str = "tests/known_failures.txt";

    /// `<folder>::<test local name>::<mf:name>`
    fn trial_name(entry: &ManifestTestEntry) -> String {
        let key = entry.key().replace('/', "::");
        format!("{key}::{}", entry.name.as_deref().unwrap_or_default())
    }

    fn run(entry: &ManifestTestEntry) -> Result<(), String> {
        match run_entry(entry) {
            TestOutcome::Passed => Ok(()),
            TestOutcome::Failed(reason) | TestOutcome::Untested(reason) => Err(reason),
        }
    }

    fn load_known_failures() -> BTreeSet<String> {
        fs::read_to_string(KNOWN_FAILURES)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_owned)
            .collect()
    }

    fn bless(entries: &[ManifestTestEntry]) {
        let mut out = String::from(
            "# Tests of the SPARQL 1.2 RL test suite that do not pass yet.\n\
             # Regenerate with: cargo test -p rudof_rl --test sparql_rl_testsuite -- --bless\n",
        );
        for entry in entries.iter().filter(|entry| run(entry).is_err()) {
            out.push_str(&trial_name(entry));
            out.push('\n');
        }
        fs::write(KNOWN_FAILURES, out).expect("writing the known failures");
    }

    pub fn main() {
        let mut raw_args: Vec<String> = std::env::args().collect();
        let bless_requested = raw_args.iter().any(|a| a == "--bless");
        raw_args.retain(|a| a != "--bless");

        // The folder of the submodule is there, but empty, if nobody downloaded it
        if !Path::new(SUITE).exists() {
            eprintln!(
                "The SPARQL-RL test suite is missing. Run: git submodule update --init rudof_rl/tests/data-shapes"
            );
            return;
        }
        let entries = read_entries(Path::new(SUITE)).expect("reading the test manifests");

        if bless_requested {
            bless(&entries);
            return;
        }

        let args = Arguments::from_iter(raw_args.into_iter().skip(1));
        let known_failures = load_known_failures();
        let trials = entries
            .into_iter()
            .map(|entry| {
                let name = trial_name(&entry);
                let known = known_failures.contains(&name);
                Trial::test(name, move || match (known, run(&entry)) {
                    (false, Ok(())) | (true, Err(_)) => Ok(()),
                    (false, Err(msg)) => Err(Failed::from(msg)),
                    (true, Ok(())) => Err(Failed::from(format!(
                        "listed in {KNOWN_FAILURES} but it passes now: remove it from the list"
                    ))),
                })
            })
            .collect();
        libtest_mimic::run(&args, trials).exit();
    }
}

fn main() {
    #[cfg(not(target_family = "wasm"))]
    run::main();
}

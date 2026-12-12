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
    use rudof_rdf::rdf_core::term::Object;
    use rudof_rdf::rdf_core::{BuildRDF, NeighsRDF, RDFFormat, Rdf};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use rudof_rl::{RuleSetIR, RuleSetParser};
    use std::collections::{BTreeSet, HashMap};
    use std::fs;
    use std::path::{Path, PathBuf};

    const SUITE: &str = "tests/data-shapes/shacl12-test-suite/tests/sparql-rl";
    const TOP_MANIFEST: &str = "manifest-sparql-rl.ttl";
    const KNOWN_FAILURES: &str = "tests/known_failures.txt";
    /// The base IRI of the tests, from `mf:assumedTestBase`.
    const TEST_BASE: &str = "https://w3c.github.io/rdf-tests/sparql-rl/";

    const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
    const SRLT: &str = "http://www.w3.org/ns/sparql-rl-tests#";
    const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

    #[derive(Clone, Copy, Debug)]
    enum Kind {
        PositiveSyntax,
        NegativeSyntax,
        PositiveWellFormedness,
        NegativeWellFormedness,
        PositiveStratification,
        NegativeStratification,
        Eval,
    }

    impl Kind {
        fn from_type(iri: &str) -> Option<Kind> {
            let local = iri.strip_prefix(SRLT)?;
            Some(match local {
                "RulesPositiveSyntaxTest" => Kind::PositiveSyntax,
                "RulesNegativeSyntaxTest" => Kind::NegativeSyntax,
                "RulesPositiveWellFormednessTest" => Kind::PositiveWellFormedness,
                "RulesNegativeWellFormednessTest" => Kind::NegativeWellFormedness,
                "RulesPositiveStratificationTest" => Kind::PositiveStratification,
                "RulesNegativeStratificationTest" => Kind::NegativeStratification,
                "RulesEvalTest" => Kind::Eval,
                _ => return None,
            })
        }
    }

    #[derive(Clone, Debug)]
    struct Entry {
        /// `<folder>::<test local name>::<mf:name>`
        name: String,
        kind: Kind,
        folder: PathBuf,
        /// The rule set file.
        rules: String,
        /// The data file of an evaluation test.
        data: Option<String>,
        /// The expected inference graph of an evaluation test.
        result: Option<String>,
    }

    /// The triples of a Turtle file, as `(subject, predicate, object)`.
    struct Triples(Vec<(Object, String, Object)>);

    impl Triples {
        fn load(path: &Path) -> Result<Triples, String> {
            let base = file_iri(path);
            let graph = OxigraphInMemory::from_path(path, &RDFFormat::Turtle, Some(&base), &ReaderMode::Strict)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let mut out = Vec::new();
            for t in graph.triples().map_err(|e| e.to_string())? {
                let (s, p, o) = rudof_rdf::rdf_core::term::Triple::into_components(t);
                let s: Object = <OxigraphInMemory as Rdf>::Term::from(s)
                    .try_into()
                    .map_err(|_| "subject".to_owned())?;
                let o: Object = o.try_into().map_err(|_| "object".to_owned())?;
                out.push((s, p.as_str().to_owned(), o));
            }
            Ok(Triples(out))
        }

        fn objects(&self, s: &Object, p: &str) -> Vec<&Object> {
            self.0
                .iter()
                .filter(|(s2, p2, _)| s2 == s && p2 == p)
                .map(|(_, _, o)| o)
                .collect()
        }

        fn object(&self, s: &Object, p: &str) -> Option<&Object> {
            self.objects(s, p).into_iter().next()
        }

        fn list<'a>(&'a self, mut node: &'a Object) -> Vec<Object> {
            let nil = Object::iri(rudof_iri::IriS::new_unchecked(&format!("{RDF}nil")));
            let mut out = Vec::new();
            while *node != nil {
                match self.object(node, &format!("{RDF}first")) {
                    Some(first) => out.push(first.clone()),
                    None => break,
                }
                match self.object(node, &format!("{RDF}rest")) {
                    Some(rest) => node = rest,
                    None => break,
                }
            }
            out
        }
    }

    fn file_iri(path: &Path) -> String {
        let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        format!("file://{}", abs.display())
    }

    /// The file of a `file:` IRI, relative to the folder of the manifest.
    fn file_name(object: &Object) -> Option<String> {
        match object {
            Object::Iri(iri) => iri.as_str().rsplit('/').next().map(str::to_owned),
            _ => None,
        }
    }

    fn manifest_entries(manifest: &Path, out: &mut Vec<Entry>) -> Result<(), String> {
        let folder = manifest.parent().unwrap_or(Path::new(".")).to_path_buf();
        let folder_name = folder
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let triples = Triples::load(manifest)?;
        let manifest_node = Object::iri(rudof_iri::IriS::new_unchecked(&file_iri(manifest)));

        for include in triples.objects(&manifest_node, &format!("{MF}include")) {
            for item in triples.list(include) {
                if let Object::Iri(iri) = item {
                    let path = iri.as_str().strip_prefix("file://").unwrap_or(iri.as_str());
                    manifest_entries(Path::new(path), out)?;
                }
            }
        }

        for entries in triples.objects(&manifest_node, &format!("{MF}entries")) {
            for test in triples.list(entries) {
                let kind = triples
                    .objects(&test, &format!("{RDF}type"))
                    .into_iter()
                    .find_map(|t| match t {
                        Object::Iri(iri) => Kind::from_type(iri.as_str()),
                        _ => None,
                    })
                    .ok_or_else(|| format!("{test}: unknown test type"))?;
                let local = match &test {
                    Object::Iri(iri) => iri.as_str().rsplit('/').next().unwrap_or_default().to_owned(),
                    other => other.to_string(),
                };
                let label = match triples.object(&test, &format!("{MF}name")) {
                    Some(Object::Literal(l)) => l.lexical_form(),
                    _ => String::new(),
                };
                let action = triples
                    .object(&test, &format!("{MF}action"))
                    .ok_or_else(|| format!("{test}: no mf:action"))?;
                let (rules, data) = match kind {
                    Kind::Eval => (
                        triples
                            .object(action, &format!("{SRLT}ruleset"))
                            .and_then(file_name)
                            .ok_or_else(|| format!("{test}: no srlt:ruleset"))?,
                        triples.object(action, &format!("{SRLT}data")).and_then(file_name),
                    ),
                    _ => (file_name(action).ok_or_else(|| format!("{test}: bad mf:action"))?, None),
                };
                let result = triples.object(&test, &format!("{MF}result")).and_then(file_name);
                out.push(Entry {
                    name: format!("{folder_name}::{local}::{label}"),
                    kind,
                    folder: folder.clone(),
                    rules,
                    data,
                    result,
                });
            }
        }
        Ok(())
    }

    fn base_iri(entry: &Entry, file: &str) -> String {
        let folder = entry.folder.file_name().unwrap_or_default().to_string_lossy();
        format!("{TEST_BASE}{folder}/{file}")
    }

    fn read_turtle(entry: &Entry, file: &str) -> Result<OxigraphInMemory, String> {
        let path = entry.folder.join(file);
        OxigraphInMemory::from_path(
            &path,
            &RDFFormat::Turtle,
            Some(&base_iri(entry, file)),
            &ReaderMode::Strict,
        )
        .map_err(|e| format!("{}: {e}", path.display()))
    }

    fn ntriples(graph: &OxigraphInMemory) -> String {
        let mut out = Vec::new();
        let _ = graph.serialize(&RDFFormat::NTriples, &mut out);
        let mut lines: Vec<_> = String::from_utf8_lossy(&out).lines().map(str::to_owned).collect();
        lines.sort();
        lines.join("\n")
    }

    fn run_entry(entry: &Entry) -> Result<(), String> {
        let path = entry.folder.join(&entry.rules);
        let src = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let base = base_iri(entry, &entry.rules);
        let parsed = RuleSetParser::parse(&src, Some(&base));

        match entry.kind {
            Kind::PositiveSyntax => parsed.map(|_| ()).map_err(|e| format!("rejected: {e}")),
            Kind::NegativeSyntax => match parsed {
                Ok(_) => Err("accepted a rule set with a syntax error".to_owned()),
                Err(_) => Ok(()),
            },
            Kind::PositiveWellFormedness => {
                let rule_set = parsed.map_err(|e| format!("parse error: {e}"))?;
                RuleSetIR::check_well_formed(&rule_set).map_err(|e| format!("rejected: {e}"))
            },
            Kind::NegativeWellFormedness => {
                let rule_set = parsed.map_err(|e| format!("parse error: {e}"))?;
                match RuleSetIR::check_well_formed(&rule_set) {
                    Ok(()) => Err("accepted a rule set that is not well formed".to_owned()),
                    Err(e) if e.is_well_formedness_error() => Ok(()),
                    Err(e) => Err(format!("unexpected error: {e}")),
                }
            },
            Kind::PositiveStratification => {
                let rule_set = parsed.map_err(|e| format!("parse error: {e}"))?;
                RuleSetIR::compile(&rule_set)
                    .map(|_| ())
                    .map_err(|e| format!("rejected: {e}"))
            },
            Kind::NegativeStratification => {
                let rule_set = parsed.map_err(|e| format!("parse error: {e}"))?;
                match RuleSetIR::compile(&rule_set) {
                    Ok(_) => Err("stratified a rule set that has no stratification".to_owned()),
                    Err(e) if e.is_stratification_error() => Ok(()),
                    Err(e) => Err(format!("unexpected error: {e}")),
                }
            },
            Kind::Eval => {
                let rule_set = parsed.map_err(|e| format!("parse error: {e}"))?;
                let ir = RuleSetIR::compile(&rule_set).map_err(|e| format!("compile error: {e}"))?;
                let data = match &entry.data {
                    Some(file) => read_turtle(entry, file)?,
                    None => OxigraphInMemory::new(),
                };
                let inferred = ir.infer(&data).map_err(|e| format!("evaluation error: {e}"))?;
                let actual: OxigraphInMemory = inferred.to_graph().map_err(|e| e.to_string())?;
                let expected = match &entry.result {
                    Some(file) => read_turtle(entry, file)?,
                    None => OxigraphInMemory::new(),
                };
                if actual.is_isomorphic(&expected) {
                    Ok(())
                } else {
                    Err(format!(
                        "the inference graph is not the expected one\n--- expected\n{}\n--- actual\n{}",
                        ntriples(&expected),
                        ntriples(&actual)
                    ))
                }
            },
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

    fn bless(entries: &[Entry]) {
        let mut out = String::from(
            "# Tests of the SPARQL 1.2 RL test suite that do not pass yet.\n\
             # Regenerate with: cargo test -p rudof_rl --test sparql_rl_testsuite -- --bless\n",
        );
        let mut by_folder: HashMap<String, (usize, usize)> = HashMap::new();
        for entry in entries {
            let folder = entry.name.split("::").next().unwrap_or_default().to_owned();
            let counts = by_folder.entry(folder).or_default();
            counts.1 += 1;
            if run_entry(entry).is_err() {
                out.push_str(&entry.name);
                out.push('\n');
            } else {
                counts.0 += 1;
            }
        }
        fs::write(KNOWN_FAILURES, out).expect("writing the known failures");
        let mut folders: Vec<_> = by_folder.into_iter().collect();
        folders.sort();
        for (folder, (passed, total)) in folders {
            eprintln!("{folder}: {passed}/{total} passed");
        }
    }

    pub fn main() {
        let mut raw_args: Vec<String> = std::env::args().collect();
        let bless_requested = raw_args.iter().any(|a| a == "--bless");
        raw_args.retain(|a| a != "--bless");

        let top = Path::new(SUITE).join(TOP_MANIFEST);
        if !top.exists() {
            eprintln!(
                "The SPARQL-RL test suite is missing. Run: git submodule update --init rudof_rl/tests/data-shapes"
            );
            return;
        }
        let mut entries = Vec::new();
        manifest_entries(&top, &mut entries).expect("reading the test manifests");

        if bless_requested {
            bless(&entries);
            return;
        }

        let args = Arguments::from_iter(raw_args.into_iter().skip(1));
        let known_failures = load_known_failures();
        let trials = entries
            .into_iter()
            .map(|entry| {
                let known = known_failures.contains(&entry.name);
                Trial::test(entry.name.clone(), move || match (known, run_entry(&entry)) {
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

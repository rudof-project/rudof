#![cfg(not(target_family = "wasm"))]
//! The EARL report, read in the way of <https://w3c.github.io/data-shapes/shacl12-test-suite/reports-srl.js>.

#[cfg(test)]
mod tests {
    use rudof_rdf::rdf_core::term::Triple;
    use rudof_rdf::rdf_core::{NeighsRDF, RDFFormat};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use srl_testsuite::earl::{ReportInfo, earl_report};
    use srl_testsuite::suite::{RunOptions, TestSuite};
    use std::collections::BTreeMap;
    use std::path::Path;

    const EARL: &str = "http://www.w3.org/ns/earl#";
    const TESTS: &str = "https://w3c.github.io/rdf-tests/sparql-rl/";
    const RUDOF: &str = "<https://github.com/rudof-project/rudof>";

    type Triples = Vec<(String, String, String)>;

    fn report(only_failed: bool) -> String {
        let suite = TestSuite::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/suite"))).unwrap();
        let result = suite.run(&RunOptions::default()).unwrap();
        let mut info = ReportInfo::new("2026-12-30T10:00:00Z").unwrap();
        info.suite_commit = Some("abc123".to_owned());
        info.rudof_commit = Some("def456".to_owned());
        earl_report(&result, &info, only_failed).unwrap()
    }

    fn triples(turtle: &str) -> Triples {
        OxigraphInMemory::from_str(turtle, &RDFFormat::Turtle, None, &ReaderMode::Strict)
            .unwrap()
            .triples()
            .unwrap()
            .map(|t| {
                let (s, p, o) = t.into_components();
                (s.to_string(), p.as_str().to_owned(), o.to_string())
            })
            .collect()
    }

    fn object(triples: &Triples, subject: &str, predicate: &str) -> Option<String> {
        let found = triples.iter().find(|(s, p, _)| s == subject && p == predicate);
        found.map(|(_, _, o)| o.clone())
    }

    /// The outcome of each test
    fn outcomes(triples: &Triples) -> BTreeMap<String, String> {
        let earl = |name: &str| format!("{EARL}{name}");
        let tests = triples.iter().filter(|(_, p, _)| *p == earl("test"));
        tests
            .map(|(assertion, _, test)| {
                assert_eq!(object(triples, assertion, &earl("subject")).unwrap(), RUDOF);
                let result = object(triples, assertion, &earl("result")).unwrap();
                assert_eq!(
                    object(triples, &result, "http://purl.org/dc/terms/date").unwrap(),
                    "\"2026-12-30T10:00:00Z\"^^<http://www.w3.org/2001/XMLSchema#dateTime>"
                );
                let outcome = object(triples, &result, &earl("outcome")).unwrap();
                let outcome = outcome.trim_matches(['<', '>']).trim_start_matches(EARL).to_owned();
                (test.trim_matches(['<', '>']).to_owned(), outcome)
            })
            .collect()
    }

    #[test]
    fn the_report_has_the_outcome_of_each_test() {
        let expected = [
            ("syntax/test_1", "passed"),
            ("syntax/test_2", "passed"),
            ("syntax/test_3", "failed"),
            ("syntax/test_10", "failed"),
            ("rules/wellformed", "passed"),
            ("rules/not-wellformed", "passed"),
            ("rules/stratified", "passed"),
            ("rules/not-stratified", "passed"),
            ("rules/unknown", "untested"),
            ("eval/pass", "passed"),
            ("eval/fail", "failed"),
        ];
        let expected = expected.map(|(test, outcome)| (format!("{TESTS}{test}"), outcome.to_owned()));
        assert_eq!(outcomes(&triples(&report(false))), BTreeMap::from(expected));
    }

    #[test]
    fn the_report_can_have_only_the_failed_tests() {
        let outcomes = outcomes(&triples(&report(true)));
        let tests: Vec<_> = outcomes.keys().map(|t| t.trim_start_matches(TESTS)).collect();
        assert_eq!(tests, ["eval/fail", "syntax/test_10", "syntax/test_3"]);
        assert!(outcomes.values().all(|o| o == "failed"));
    }

    #[test]
    fn the_report_describes_rudof() {
        let triples = triples(&report(false));
        let doap = |name: &str| object(&triples, RUDOF, &format!("http://usefulinc.com/ns/doap#{name}")).unwrap();
        assert_eq!(
            doap("name"),
            format!("\"rudof {} (commit def456)\"", env!("CARGO_PKG_VERSION"))
        );
        let release = doap("release");
        let revision = object(&triples, &release, "http://usefulinc.com/ns/doap#revision").unwrap();
        assert_eq!(revision, format!("\"{}\"", env!("CARGO_PKG_VERSION")));
        assert_eq!(doap("programming-language"), "\"Rust\"");
        assert_eq!(doap("homepage"), "<https://rudof-project.github.io/rudof/>");
        let description = doap("description");
        assert!(
            description.contains("SPARQL 1.2 RL") && description.contains("commit abc123"),
            "{description}"
        );
        let document =
            "<https://w3c.github.io/data-shapes/shacl12-test-suite/reports/sparql-rl/rudof-sparql-rl-earl.ttl>";
        assert_eq!(
            object(&triples, document, "http://xmlns.com/foaf/0.1/primaryTopic").unwrap(),
            RUDOF
        );
    }

    #[test]
    fn the_report_has_no_paths_of_the_local_computer() {
        let report = report(false);
        assert!(!report.contains(env!("CARGO_MANIFEST_DIR")), "{report}");
        assert!(!report.contains("file:"), "{report}");
    }

    #[test]
    fn the_failures_have_a_short_reason() {
        let triples = triples(&report(false));
        let infos: Vec<_> = triples.iter().filter(|(_, p, _)| *p == format!("{EARL}info")).collect();
        // The three failed tests and the untested one
        assert_eq!(infos.len(), 4);
        assert!(report(false).lines().all(|line| line.len() < 1000));
        assert!(infos.iter().all(|(_, _, info)| !info.contains("\\n")), "{infos:?}");
    }

    #[test]
    fn two_reports_of_the_same_results_are_equal() {
        // The W3C keeps the reports in git, so a new report must change only the lines of the new results
        let first = report(false);
        assert_eq!(first, report(false));
        let position = |test: &str| first.find(&format!("earl:test <{TESTS}{test}>")).unwrap();
        assert!(position("syntax/test_3") < position("syntax/test_10"));
        assert!(position("syntax/test_10") < position("eval/pass"));
    }
}

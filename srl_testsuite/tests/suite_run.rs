#![cfg(not(target_family = "wasm"))]
//! The selection and the execution of the tests of a suite, and the text output of the results.

#[cfg(test)]
mod tests {
    use srl_testsuite::print_result_mode::PrintResultMode;
    use srl_testsuite::run_mode::RunMode;
    use srl_testsuite::run_result::SuiteRunResult;
    use srl_testsuite::runner::TestOutcome;
    use srl_testsuite::suite::{RunOptions, TestSuite};
    use std::path::Path;

    const TOTAL: &str = "Passed: 7, Failed: 3, Untested: 1, Total: 11\n";

    fn suite() -> TestSuite {
        TestSuite::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/suite"))).unwrap()
    }

    fn run(options: &RunOptions) -> SuiteRunResult {
        suite().run(options).unwrap()
    }

    fn select(name: &str) -> RunOptions {
        RunOptions {
            entries: Some(vec![name.to_owned()]),
            ..RunOptions::default()
        }
    }

    fn keys(result: &SuiteRunResult) -> Vec<&str> {
        result.results.iter().map(|r| r.entry.key()).collect()
    }

    fn print(mode: PrintResultMode, options: &RunOptions) -> String {
        mode.render(&run(options)).unwrap()
    }

    #[test]
    fn the_tests_have_the_order_of_the_manifests() {
        let result = run(&RunOptions::default());
        assert_eq!(
            keys(&result),
            [
                "syntax/test_1",
                "syntax/test_2",
                "syntax/test_3",
                "syntax/test_10",
                "rules/wellformed",
                "rules/not-wellformed",
                "rules/stratified",
                "rules/not-stratified",
                "rules/unknown",
                "eval/pass",
                "eval/fail",
            ]
        );
        assert_eq!(
            result.results[0].entry.iri,
            "https://w3c.github.io/rdf-tests/sparql-rl/syntax/test_1"
        );
    }

    #[test]
    fn a_test_fails_if_rudof_does_not_do_what_it_says() {
        let result = run(&RunOptions::default());
        for item in &result.results {
            let reason = match item.entry.key() {
                "syntax/test_3" => "rejected: ",
                "syntax/test_10" => "accepted a rule set with a syntax error",
                "eval/fail" => "the inference graph is not the expected one",
                "rules/unknown" => {
                    assert!(matches!(&item.outcome, TestOutcome::Untested(r) if r.contains("RulesUnknownTest")));
                    continue;
                },
                key => {
                    assert_eq!(item.outcome, TestOutcome::Passed, "{key}");
                    continue;
                },
            };
            assert!(
                matches!(&item.outcome, TestOutcome::Failed(r) if r.starts_with(reason)),
                "{:?}",
                item.outcome
            );
        }
    }

    #[test]
    fn a_run_can_select_tests_by_name() {
        for name in [
            "syntax/test_1",
            "test_1",
            "good.srl",
            "https://w3c.github.io/rdf-tests/sparql-rl/syntax/test_1",
        ] {
            assert_eq!(keys(&run(&select(name))), ["syntax/test_1"], "{name}");
        }
        // A folder selects its tests
        assert_eq!(keys(&run(&select("eval"))), ["eval/pass", "eval/fail"]);
    }

    #[test]
    fn a_name_without_a_test_is_an_error() {
        let error = suite().run(&select("eval/pas")).unwrap_err().to_string();
        assert!(error.contains("eval/pas"), "{error}");
    }

    #[test]
    fn an_excluded_test_is_untested() {
        let result = run(&RunOptions {
            excluded: vec!["eval/fail".to_owned()],
            ..RunOptions::default()
        });
        assert_eq!((result.passed(), result.failed(), result.untested()), (7, 2, 2));
    }

    #[test]
    fn fail_first_error_stops_after_the_first_failed_test() {
        let result = run(&RunOptions {
            run_mode: RunMode::FailFirstError,
            ..RunOptions::default()
        });
        assert_eq!(keys(&result), ["syntax/test_1", "syntax/test_2", "syntax/test_3"]);
    }

    #[test]
    fn summary_has_a_row_for_each_folder() {
        let expected = format!(
            "Directory  Tests  Passed  Failed  Untested\n\
             syntax         4       2       2         0   50%\n\
             rules          5       4       0         1   80%\n\
             eval           2       1       1         0   50%\n\
             {TOTAL}"
        );
        assert_eq!(print(PrintResultMode::Summary, &RunOptions::default()), expected);
    }

    #[test]
    fn the_lists_have_the_names_of_the_tests() {
        let all = RunOptions::default();
        assert_eq!(print(PrintResultMode::Basic, &all), TOTAL);
        assert_eq!(
            print(PrintResultMode::FailedSimple, &all),
            format!(
                "--- Failed ---\n\
                 syntax/test_3 (bad.srl as a positive test)\n\
                 syntax/test_10 (good.srl as a negative test)\n\
                 eval/fail\n{TOTAL}"
            )
        );
        let failed = print(PrintResultMode::Failed, &all);
        assert!(
            failed.contains("\neval/fail: the inference graph is not the expected one\n"),
            "{failed}"
        );
        let untested = print(PrintResultMode::Untested, &all);
        assert!(untested.starts_with("--- Untested ---\nrules/unknown: "), "{untested}");
    }

    #[test]
    fn detail_shows_the_difference_and_the_rules() {
        let text = print(PrintResultMode::Detail, &select("eval/fail"));
        for line in [
            "=== eval/fail ===",
            "Type:     srlt:RulesEvalTest",
            "Result:   failed",
            "--- Expected ---",
            "<http://example.org/alice> <http://example.org/parent> <http://example.org/bob> .",
            "--- Actual ---",
            "<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> .",
            "--- Rules ---",
            "RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }",
        ] {
            assert!(text.lines().any(|l| l == line), "no line {line:?} in\n{text}");
        }
        // Only the failed tests, if the options do not name the tests
        assert!(!print(PrintResultMode::Detail, &RunOptions::default()).contains("eval/pass"));
        assert!(print(PrintResultMode::Detail, &select("eval/pass")).contains("Result:   passed"));
    }
}

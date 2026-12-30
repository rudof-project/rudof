#![cfg(not(target_family = "wasm"))]
//! The selection and the execution of the tests of a suite.

#[cfg(test)]
mod tests {
    use shacl_testsuite::run_mode::RunMode;
    use shacl_testsuite::run_result::SuiteRunResult;
    use shacl_testsuite::runner::{Engine, TestOutcome};
    use shacl_testsuite::suite::{RunOptions, TestSuite};
    use std::path::Path;

    fn suite() -> TestSuite {
        TestSuite::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/suite"))).unwrap()
    }

    fn run(options: &RunOptions) -> SuiteRunResult {
        suite().run(options).unwrap()
    }

    fn keys(result: &SuiteRunResult) -> Vec<&str> {
        result.results.iter().map(|r| r.entry.key()).collect()
    }

    fn outcome<'a>(result: &'a SuiteRunResult, key: &str) -> &'a TestOutcome {
        &result.results.iter().find(|r| r.entry.key() == key).unwrap().outcome
    }

    #[test]
    fn a_suite_has_all_the_tests_of_its_manifests() {
        // Also the tests that are not approved and the ones of an unknown type: the W3C page counts them
        assert_eq!(
            keys(&run(&RunOptions::default())),
            [
                "core/fail-001",
                "core/pass-001",
                "core/proposed-001",
                "node-expr/several-fail",
                "node-expr/several-pass",
                "ui/order-001"
            ]
        );
    }

    #[test]
    fn each_test_of_a_file_has_its_own_result() {
        let result = run(&RunOptions::default());
        assert!(matches!(
            outcome(&result, "node-expr/several-pass"),
            TestOutcome::Passed
        ));
        assert!(matches!(
            outcome(&result, "node-expr/several-fail"),
            TestOutcome::Failed(_)
        ));
    }

    #[test]
    fn a_test_of_an_unknown_type_is_untested() {
        let result = run(&RunOptions::default());
        match outcome(&result, "ui/order-001") {
            TestOutcome::Untested(reason) => assert!(reason.contains("EvalUnknown"), "{reason}"),
            other => panic!("{other:?}"),
        }
        assert_eq!((result.passed(), result.failed(), result.untested()), (3, 2, 1));
    }

    #[test]
    fn the_tests_of_the_order_compare_the_sequence_and_the_groups() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ui_order");
        let result = TestSuite::load(Path::new(folder)).unwrap().run(&RunOptions::default());
        let result = result.unwrap();
        for (key, expected) in [
            ("ui/groups-pass", None),
            ("ui/groups-wrong-member", Some("( ex:Phone ex:Email )")),
            ("ui/groups-wrong-order", Some("( ex:Phone ex:Email )")),
            ("ui/roles-pass", None),
            ("ui/roles-missing", Some("( ex:Phone ex:Name )")),
            ("ui/columns-pass", None),
            ("ui/columns-extra", Some("( ex:Name ex:Phone ex:Email )")),
            ("ui/unknown-context", Some("ex:OtherOrder")),
        ] {
            match (outcome(&result, key), expected) {
                (TestOutcome::Passed, None) => {},
                (TestOutcome::Failed(reason), Some(text)) => {
                    let reason = reason.replace("<http://example.org/", "ex:").replace('>', "");
                    let reason = reason.replace("<http://www.w3.org/ns/shacl-test#", "ex:");
                    assert!(reason.contains(text), "{key}: {reason}");
                },
                (other, _) => panic!("{key}: {other:?}"),
            }
        }
    }

    #[test]
    fn the_criteria_come_from_the_test_or_from_its_folder() {
        let result = run(&RunOptions::default());
        let criteria = |key: &str| {
            let entry = &result.results.iter().find(|r| r.entry.key() == key).unwrap().entry;
            entry.criteria.clone()
        };
        assert_eq!(criteria("core/pass-001"), ["Core"]);
        assert_eq!(criteria("core/fail-001"), ["Core", "SPARQLValidation"]);
        assert_eq!(criteria("node-expr/several-pass"), ["NodeExpr"]);
        assert_eq!(criteria("ui/order-001"), ["Unspecified"]);
    }

    #[test]
    fn a_run_can_select_tests_by_name() {
        let select = |name: &str| RunOptions {
            entries: Some(vec![name.to_owned()]),
            ..RunOptions::default()
        };
        assert_eq!(keys(&run(&select("core/pass-001"))), ["core/pass-001"]);
        assert_eq!(
            keys(&run(&select("urn:x-shacl-test:/core/pass-001"))),
            ["core/pass-001"]
        );
        assert_eq!(keys(&run(&select("pass-001"))), ["core/pass-001"]);
        // A folder selects its tests
        assert_eq!(
            keys(&run(&select("node-expr"))),
            ["node-expr/several-fail", "node-expr/several-pass"]
        );
    }

    #[test]
    fn a_name_without_a_test_is_an_error() {
        let options = RunOptions {
            entries: Some(vec!["core/pass-001".to_owned(), "core/pas".to_owned()]),
            ..RunOptions::default()
        };
        let error = suite().run(&options).unwrap_err().to_string();
        assert!(
            error.contains("core/pas") && !error.contains("core/pass-001"),
            "{error}"
        );
    }

    #[test]
    fn a_run_can_select_tests_by_criterion() {
        let options = RunOptions {
            criteria: Some(vec!["SPARQLValidation".to_owned()]),
            ..RunOptions::default()
        };
        assert_eq!(keys(&run(&options)), ["core/fail-001"]);

        let options = RunOptions {
            criteria: Some(vec!["Cor".to_owned()]),
            ..RunOptions::default()
        };
        let error = suite().run(&options).unwrap_err().to_string();
        assert!(error.contains("Cor") && error.contains("NodeExpr"), "{error}");
    }

    #[test]
    fn an_excluded_test_is_untested() {
        let options = RunOptions {
            excluded: vec!["core/fail-001".to_owned()],
            ..RunOptions::default()
        };
        let result = run(&options);
        assert!(matches!(outcome(&result, "core/fail-001"), TestOutcome::Untested(_)));
        assert_eq!(result.results.len(), 6);
    }

    #[test]
    fn fail_first_error_stops_after_the_first_failed_test() {
        let options = RunOptions {
            run_mode: RunMode::FailFirstError,
            ..RunOptions::default()
        };
        assert_eq!(keys(&run(&options)), ["core/fail-001"]);
    }

    #[test]
    fn a_failure_shows_the_difference_of_the_reports() {
        for engine in [Engine::Native, Engine::Sparql] {
            let options = RunOptions {
                engine,
                entries: Some(vec!["core/fail-001".to_owned()]),
                ..RunOptions::default()
            };
            let result = run(&options);
            let TestOutcome::Failed(message) = outcome(&result, "core/fail-001") else {
                panic!("core/fail-001 should fail");
            };
            let expected = format!(
                "{engine} engine: 0 missing results, 1 unexpected result, sh:conforms is false\n\
             Unexpected results:\n\
             - focus node: http://example.org/alice\n  \
               component: http://www.w3.org/ns/shacl#MinCountConstraintComponent\n  \
               path: http://example.org/name\n  \
               severity: http://www.w3.org/ns/shacl#Violation\n  \
               source shape: http://example.org/PersonName"
            );
            assert_eq!(message, &expected);
        }
    }

    #[test]
    fn a_failure_of_a_node_expression_shows_the_values() {
        let result = run(&RunOptions::default());
        let TestOutcome::Failed(message) = outcome(&result, "node-expr/several-fail") else {
            panic!("node-expr/several-fail should fail");
        };
        assert!(
            message.starts_with("the output nodes are not the expected ones\n"),
            "{message}"
        );
        assert!(
            message.contains("Expected: ( \"4\"") && message.contains("Actual:   ( \"3\""),
            "{message}"
        );
    }
}

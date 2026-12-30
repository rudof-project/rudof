#![cfg(not(target_family = "wasm"))]
//! The text output of each result mode.

#[cfg(test)]
mod tests {
    use shacl_testsuite::print_result_mode::PrintResultMode;
    use shacl_testsuite::suite::{RunOptions, TestSuite};
    use std::path::Path;

    fn print(mode: PrintResultMode, entry: Option<&str>) -> String {
        let suite = TestSuite::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/suite"))).unwrap();
        let options = RunOptions {
            entries: entry.map(|e| vec![e.to_owned()]),
            ..RunOptions::default()
        };
        mode.render(&suite.run(&options).unwrap()).unwrap()
    }

    const TOTAL: &str = "Passed: 3, Failed: 2, Untested: 1, Total: 6\n";

    #[test]
    fn basic_is_one_line() {
        assert_eq!(print(PrintResultMode::Basic, None), TOTAL);
    }

    #[test]
    fn summary_has_a_row_for_each_criterion() {
        // core/fail-001 has two criteria, so it is in two rows. The order is the one of the W3C page.
        let expected = format!(
            "Criterion         Tests  Passed  Failed  Untested\n\
         Core                  3       2       1         0   66%\n\
         NodeExpr              2       1       1         0   50%\n\
         SPARQLValidation      1       0       1         0    0%\n\
         Unspecified           1       0       0         1    0%\n\
         {TOTAL}"
        );
        assert_eq!(print(PrintResultMode::Summary, None), expected);
    }

    #[test]
    fn failed_simple_has_only_the_names() {
        assert_eq!(
            print(PrintResultMode::FailedSimple, None),
            format!("--- Failed ---\ncore/fail-001\nnode-expr/several-fail\n{TOTAL}")
        );
    }

    #[test]
    fn failed_has_the_reason_in_one_line() {
        assert_eq!(
            print(PrintResultMode::Failed, None),
            format!(
                "--- Failed ---\n\
             core/fail-001: native engine: 0 missing results, 1 unexpected result, sh:conforms is false\n\
             node-expr/several-fail: the output nodes are not the expected ones\n{TOTAL}"
            )
        );
    }

    #[test]
    fn passed_and_untested_list_their_tests() {
        let passed = print(PrintResultMode::Passed, None);
        assert!(passed.starts_with("--- Passed ---\ncore/pass-001\ncore/proposed-001\nnode-expr/several-pass\n"));
        let untested = print(PrintResultMode::Untested, None);
        assert!(untested.starts_with("--- Untested ---\nui/order-001: "), "{untested}");
    }

    #[test]
    fn detail_describes_the_failed_tests() {
        let text = print(PrintResultMode::Detail, None);
        assert!(text.contains("core/fail-001") && text.contains("node-expr/several-fail"));
        assert!(
            !text.contains("core/pass-001") && !text.contains("ui/order-001"),
            "{text}"
        );
    }

    #[test]
    fn detail_describes_the_selected_test() {
        let text = print(PrintResultMode::Detail, Some("core/fail-001"));
        let file = Path::new("tests/fixtures/suite/tests/core/fail-001.ttl");
        for line in [
            "=== core/fail-001 ===",
            "Label:    A wrong expected report",
            "Type:     sht:Validate",
            "Criteria: Core, SPARQLValidation",
            "Status:   approved",
            "Result:   failed",
            "- focus node: http://example.org/alice",
            // The contents of the test file
            "<fail-001> a sht:Validate ;",
        ] {
            assert!(text.lines().any(|l| l == line), "no line {line:?} in\n{text}");
        }
        let shown = text.lines().find(|l| l.starts_with("File:")).unwrap();
        assert!(
            Path::new(shown.trim_start_matches("File:").trim()).ends_with(file),
            "{shown}"
        );
    }

    #[test]
    fn detail_also_describes_a_passed_test_if_it_is_selected() {
        let text = print(PrintResultMode::Detail, Some("core/pass-001"));
        assert!(text.contains("Result:   passed"), "{text}");
    }
}

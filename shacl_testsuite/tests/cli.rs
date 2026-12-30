#![cfg(not(target_family = "wasm"))]
//! The command line of the runner.

#[cfg(test)]
mod tests {
    use std::process::{Command, Output};

    const SUITE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/suite");

    fn run(args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_shacl_testsuite"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
            .args(["--suite", SUITE])
            .args(args)
            .output()
            .unwrap()
    }

    fn stdout(output: &Output) -> String {
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout.clone()).unwrap()
    }

    #[test]
    fn the_default_output_is_the_summary() {
        let text = stdout(&run(&[]));
        assert!(text.starts_with("Criterion") && text.ends_with("Total: 6\n"), "{text}");
    }

    #[test]
    fn the_options_select_the_tests_and_the_output() {
        assert_eq!(
            stdout(&run(&["-t", "NodeExpr", "-p", "failed-simple"])),
            "--- Failed ---\nnode-expr/several-fail\nPassed: 1, Failed: 1, Untested: 0, Total: 2\n"
        );
        assert_eq!(
            stdout(&run(&["-e", "core/pass-001", "-e", "core/fail-001", "-p", "basic"])),
            "Passed: 1, Failed: 1, Untested: 0, Total: 2\n"
        );
    }

    #[test]
    fn the_earl_report_can_go_to_a_file() {
        let folder = std::env::temp_dir().join(format!("shacl_testsuite-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("report.ttl");
        let output = run(&["-p", "earl", "-o", file.to_str().unwrap()]);
        assert_eq!(stdout(&output), "");
        let messages = String::from_utf8(output.stderr).unwrap();
        assert!(
            messages.contains("Passed: 3, Failed: 2, Untested: 1, Total: 6"),
            "{messages}"
        );
        let report = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(report.matches("earl:Assertion").count(), 6, "{report}");
    }

    #[test]
    fn an_unknown_test_is_an_error() {
        let output = run(&["-e", "core/unknown"]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("core/unknown"));
    }
}

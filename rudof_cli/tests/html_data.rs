//! `--data-format html`: the commands read the RDF of the microdata in HTML documents.

#![cfg(not(target_family = "wasm"))]

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const BASE: &str = "http://example.org/people";

struct Output {
    stdout: String,
    stderr: String,
    success: bool,
}

fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn rudof(args: &[&str], stdin: &str) -> Output {
    let home = tempfile::tempdir().expect("failed to create a temporary HOME");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rudof"))
        .args(args)
        .env("HOME", home.path())
        .env_remove("FORCE_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run rudof");
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let out = Output {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        success: output.status.success(),
    };
    assert!(out.success, "rudof {args:?} failed:\n{}\n{}", out.stdout, out.stderr);
    out
}

const ALICE: &str = r#"<http://example.org/people#alice> <http://schema.org/name> "Alice" ."#;
const BOB: &str = r#"<http://example.org/people#bob> <http://schema.org/name> "Bob" ."#;
const CAROL: &str = r#"<http://example.org/people#carol> <http://schema.org/name> "Carol" ."#;

/// Which of Alice (microdata), Bob (RDFa) and Carol (JSON-LD) `data` prints.
fn people_in_mixed(extra: &[&str]) -> [bool; 3] {
    let html = fixture("people_mixed.html");
    let mut args = vec!["data", &html, "--data-format", "html", "--base", BASE, "-r", "ntriples"];
    args.extend_from_slice(extra);
    let out = rudof(&args, "").stdout;
    [ALICE, BOB, CAROL].map(|triple| out.contains(triple))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn html_extract_defaults_to_any() {
        assert_eq!(people_in_mixed(&[]), [true, true, true]);
        assert_eq!(people_in_mixed(&["--html-extract", "any"]), [true, true, true]);
    }

    #[test]
    fn html_extract_selects_one_syntax() {
        assert_eq!(people_in_mixed(&["--html-extract", "microdata"]), [true, false, false]);
        assert_eq!(people_in_mixed(&["--html-extract", "rdfa"]), [false, true, false]);
        assert_eq!(people_in_mixed(&["--html-extract", "jsonld"]), [false, false, true]);
    }

    #[test]
    fn shell_html_extract() {
        let html = fixture("people_mixed.html");
        // The first line loads and prints a stats line. The second, bare line shows the data.
        let script =
            format!("data {html} --data-format html --html-extract rdfa --base {BASE}\ndata -r ntriples\nexit\n");
        let out = rudof(&["shell"], &script);
        assert!(out.stdout.contains("http://example.org/people#bob"), "{}", out.stdout);
        assert!(
            !out.stdout.contains("http://example.org/people#alice"),
            "{}",
            out.stdout
        );
    }

    #[test]
    fn data_reads_html() {
        let html = fixture("people.html");
        let out = rudof(
            &["data", &html, "--data-format", "html", "--base", BASE, "-r", "ntriples"],
            "",
        );
        assert!(
            out.stdout
                .contains(r#"<http://example.org/people#alice> <http://schema.org/name> "Alice"@en ."#),
            "{}",
            out.stdout
        );
        assert_eq!(out.stdout.lines().count(), 6, "{}", out.stdout);
    }

    #[test]
    fn shex_validate_html() {
        let (html, schema) = (fixture("people.html"), fixture("people.shex"));
        let out = rudof(
            &[
                "shex-validate",
                &html,
                "--data-format",
                "html",
                "--base-data",
                BASE,
                "-s",
                &schema,
                "-n",
                "http://example.org/people#alice",
                "-l",
                "http://example.org/Person",
                "--base-schema",
                "http://example.org/people",
            ],
            "",
        );
        assert!(out.stdout.contains("Shape passed"), "{}\n{}", out.stdout, out.stderr);
    }

    #[test]
    fn query_html() {
        let html = fixture("people.html");
        let query = "PREFIX schema: <http://schema.org/> SELECT ?name WHERE { ?p schema:name ?name }";
        let out = rudof(
            &["query", &html, "--data-format", "html", "--base", BASE, "-q", query],
            "",
        );
        assert!(
            out.stdout.contains("Alice") && out.stdout.contains("Bob"),
            "{}",
            out.stdout
        );
    }

    #[test]
    fn shell_loads_html() {
        let html = fixture("people.html");
        let script = format!("data {html} --data-format html --base {BASE}\nexit\n");
        let out = rudof(&["shell"], &script);
        assert!(
            out.stdout.contains("6 triple(s) loaded"),
            "{}\n{}",
            out.stdout,
            out.stderr
        );
    }
}

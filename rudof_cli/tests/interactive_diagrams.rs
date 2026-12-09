//! The `html` result format and the `d3`, `cytoscape` and `jointjs` values of `--viz-engine`,
//! in the command line and in the shell.

#![cfg(not(target_family = "wasm"))]

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

struct Output {
    stdout: String,
    stderr: String,
    success: bool,
}

fn rudof_in(dir: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let home = tempfile::tempdir().expect("failed to create temp HOME");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rudof"))
        .args(args)
        .current_dir(dir)
        .env("HOME", home.path())
        .env_remove("FORCE_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn rudof");
    {
        let mut child_stdin = child.stdin.take().expect("stdin is piped");
        if let Some(input) = stdin {
            child_stdin.write_all(input.as_bytes()).expect("failed to write stdin");
        }
    }
    let output = child.wait_with_output().expect("failed to wait for rudof");
    Output {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        success: output.status.success(),
    }
}

const DATA: &str = r#"prefix : <http://example.org/>
:alice :knows :bob ; :name "Alice" .
"#;

const SCHEMA: &str = r#"prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :worksFor @:Company * }
:Company { :name xsd:string }
"#;

fn fixtures() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("failed to create temp dir");
    std::fs::write(dir.path().join("data.ttl"), DATA).unwrap();
    std::fs::write(dir.path().join("schema.shex"), SCHEMA).unwrap();
    dir
}

fn assert_page(out: &Output, library: &str) {
    assert!(out.success, "rudof failed: {}", out.stderr);
    assert!(
        out.stdout.starts_with("<!DOCTYPE html>"),
        "not an HTML page: {}",
        out.stdout
    );
    assert!(out.stdout.contains(library), "the page doesn't load {library}");
}

const ENGINES: [(&str, &str); 3] = [
    ("d3", "/d3@"),
    ("cytoscape", "/cytoscape@"),
    ("jointjs", "/@joint/core@"),
];

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn data_as_an_interactive_page_with_each_engine() {
        let dir = fixtures();
        for (engine, library) in ENGINES {
            let out = rudof_in(
                dir.path(),
                &["data", "data.ttl", "-r", "html", "--viz-engine", engine],
                None,
            );
            assert_page(&out, library);
            assert!(out.stdout.contains(r#""label":":alice""#), "{engine}: {}", out.stdout);
        }
    }

    #[test]
    fn data_as_an_interactive_page_uses_d3_by_default() {
        let dir = fixtures();
        let out = rudof_in(dir.path(), &["data", "data.ttl", "-r", "html"], None);
        assert_page(&out, "/d3@");
    }

    #[test]
    fn data_as_an_interactive_page_rejects_an_image_engine() {
        let dir = fixtures();
        let out = rudof_in(
            dir.path(),
            &["data", "data.ttl", "-r", "html", "--viz-engine", "plantuml"],
            None,
        );
        assert!(!out.success);
        assert!(out.stderr.contains("d3, cytoscape or jointjs"), "{}", out.stderr);
    }

    #[test]
    fn shex_schema_as_an_interactive_page_with_each_engine() {
        let dir = fixtures();
        for (engine, library) in ENGINES {
            let out = rudof_in(
                dir.path(),
                &["shex", "-s", "schema.shex", "-r", "html", "--viz-engine", engine],
                None,
            );
            assert_page(&out, library);
            assert!(out.stdout.contains(r#""label":":Person""#), "{engine}");
        }
    }

    #[test]
    fn uml_conversion_as_an_interactive_page_with_each_engine() {
        let dir = fixtures();
        for (engine, library) in ENGINES {
            let out = rudof_in(
                dir.path(),
                &[
                    "convert",
                    "-s",
                    "schema.shex",
                    "-m",
                    "shex",
                    "-x",
                    "uml",
                    "-r",
                    "html",
                    "--viz-engine",
                    engine,
                ],
                None,
            );
            assert_page(&out, library);
            assert!(out.stdout.contains(r#""label":":worksFor""#), "{engine}");
        }
    }

    #[test]
    fn shell_writes_interactive_pages() {
        let dir = fixtures();
        let out = rudof_in(
            dir.path(),
            &["shell"],
            Some("data data.ttl\ndata -r html --viz-engine jointjs\nexit\n"),
        );
        assert!(out.stdout.contains("<!DOCTYPE html>"), "{}\n{}", out.stdout, out.stderr);
        assert!(out.stdout.contains("/@joint/core@"), "{}", out.stdout);
    }
}

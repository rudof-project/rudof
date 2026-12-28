//! Regression test for the `convert` command's `-t`/`--target-folder` flag.
//!
//! `commands/convert.rs` used to forward `-o`/`--output-file` (a single-file
//! flag shared by every command) into the HTML backend's output-folder
//! parameter, while silently ignoring the dedicated `-t`/`--target-folder`
//! flag. That made `-t` a no-op and produced "Output folder must be
//! specified for HTML conversion" even when `-t` was passed.

#![cfg(not(target_family = "wasm"))]

use std::path::Path;
use std::process::{Command, Stdio};

struct Output {
    stdout: String,
    stderr: String,
}

fn rudof_in(dir: &Path, args: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_rudof"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn rudof")
        .wait_with_output()
        .expect("failed to wait for rudof");

    Output {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

const SCHEMA_SHEX: &str = r#"PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:PersonShape {
  :name xsd:string
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_to_html_accepts_target_folder_flag() {
        let dir = tempfile::tempdir().expect("failed to create temp dir for convert test");
        std::fs::write(dir.path().join("schema.shex"), SCHEMA_SHEX).expect("failed to write schema fixture");

        let out = rudof_in(
            dir.path(),
            &[
                "convert",
                "-s",
                "schema.shex",
                "-m",
                "shex",
                "-x",
                "html",
                "-t",
                "html_output",
            ],
        );

        // Whether or not this environment has PlantUML available for diagram
        // rendering, `-t` must be recognized as the output folder: the specific
        // "must be specified" error is what regresses if `-t` gets ignored again.
        assert!(
            !out.stderr.contains("Output folder must be specified"),
            "expected -t/--target-folder to be honored, got stdout:\n{}\nstderr:\n{}",
            out.stdout,
            out.stderr
        );
    }

    /// A schema and its shape map become SHACL shapes with targets, and the other way around.
    #[test]
    fn convert_a_shapemap_to_targets_and_back() {
        let dir = tempfile::tempdir().expect("failed to create temp dir for convert test");
        let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).expect("failed to write");
        write("schema.shex", SCHEMA_SHEX);
        write("people.sm", ":alice@:PersonShape,\n{ FOCUS :name _ }@:PersonShape");
        let shacl = rudof_in(
            dir.path(),
            &[
                "convert",
                "-m",
                "shex",
                "-s",
                "schema.shex",
                "-x",
                "shacl",
                "-r",
                "turtle",
                "--shapemap",
                "people.sm",
            ],
        );
        for target in ["sh:targetNode :alice", "sh:targetSubjectsOf :name"] {
            assert!(shacl.stdout.contains(target), "{}\n{}", shacl.stdout, shacl.stderr);
        }

        write("shapes.ttl", &shacl.stdout);
        let shapemap = rudof_in(
            dir.path(),
            &[
                "convert",
                "-m",
                "shacl",
                "-s",
                "shapes.ttl",
                "-f",
                "turtle",
                "-x",
                "shapemap",
            ],
        );
        let mut associations: Vec<&str> = shapemap.stdout.trim().split(",\n").collect();
        associations.sort_unstable();
        assert_eq!(
            associations,
            [
                "<http://example.org/alice>@<http://example.org/PersonShape>",
                "{ FOCUS <http://example.org/name> _ }@<http://example.org/PersonShape>",
            ],
            "{}",
            shapemap.stderr
        );
    }

    /// The input format depends on the input mode if there is no `-f`.
    #[test]
    fn convert_through_coshamo_with_the_default_formats() {
        let dir = tempfile::tempdir().expect("failed to create temp dir for convert test");
        std::fs::write(dir.path().join("schema.shex"), SCHEMA_SHEX).expect("failed to write");
        let convert = |from: &str, to: &str, format: &str, source: &str, target: &str| {
            let args = ["convert", "-m", from, "-x", to, "-r", format, "-s", source];
            let out = rudof_in(dir.path(), &args);
            std::fs::write(dir.path().join(target), &out.stdout).expect("failed to write");
            assert!(out.stdout.contains("name"), "{}\n{}", out.stdout, out.stderr);
            out.stdout
        };
        convert("shex", "coshamo", "default", "schema.shex", "model.yaml");
        convert("coshamo", "shacl", "turtle", "model.yaml", "shapes.ttl");
        convert("shacl", "dctap", "csv", "shapes.ttl", "profile.csv");
        convert("dctap", "uml", "plantuml", "profile.csv", "profile.puml");
        convert("coshamo", "rdf-config", "yaml", "model.yaml", "rdf-config.yaml");
        convert("rdf-config", "shex", "shexc", "rdf-config.yaml", "again.shex");
        convert("uml", "shex", "shexc", "profile.puml", "diagram.shex");
    }
}

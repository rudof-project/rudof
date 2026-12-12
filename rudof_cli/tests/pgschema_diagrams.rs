//! `rudof pgschema` draws PG-Schemas with the visualization result formats.

#![cfg(not(target_family = "wasm"))]

use std::path::PathBuf;
use std::process::Command;

fn demo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/property_graphs/demo.pgs")
}

fn rudof_pgschema(args: &[&str]) -> (bool, String, String) {
    let home = tempfile::tempdir().expect("failed to create temp HOME");
    let schema = demo();
    let mut all = vec!["pgschema", "-s", schema.to_str().unwrap()];
    all.extend_from_slice(args);
    let output = Command::new(env!("CARGO_BIN_EXE_rudof"))
        .args(&all)
        .env("HOME", home.path())
        .output()
        .expect("failed to run rudof");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn pgschema_as_plantuml() {
        let (success, text, stderr) = rudof_pgschema(&["-r", "plantuml"]);
        assert!(success, "rudof failed: {stderr}");
        assert!(text.contains(r#"class "StudentType : Student""#), "{text}");
        assert!(text.contains("credits: INTEGER CHECK > 3"), "{text}");
    }

    #[test]
    fn pgschema_as_an_interactive_page() {
        let (success, text, stderr) = rudof_pgschema(&["-r", "html", "--viz-engine", "jointjs"]);
        assert!(success, "rudof failed: {stderr}");
        assert!(text.starts_with("<!DOCTYPE html>"), "{text}");
        assert!(text.contains("/@joint/core@"), "{text}");
        assert!(text.contains("EnrolledInType : EnrolledIn"), "{text}");
    }

    #[test]
    fn a_pgschema_cannot_be_read_in_a_visual_format() {
        let (success, _, stderr) = rudof_pgschema(&["-f", "svg"]);
        assert!(!success);
        assert!(stderr.contains("can only be written"), "{stderr}");
    }
}

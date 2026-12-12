//! `rudof shacl` draws SHACL shapes graphs with the visualization result formats.

#![cfg(not(target_family = "wasm"))]

use std::path::PathBuf;
use std::process::Command;

fn shapes() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/shacl/timbl_shapes.ttl")
}

fn rudof_shacl(args: &[&str]) -> (bool, String, String) {
    let home = tempfile::tempdir().expect("failed to create temp HOME");
    let shapes = shapes();
    let mut all = vec!["shacl", "-s", shapes.to_str().unwrap()];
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
    fn shapes_as_plantuml() {
        let (success, text, stderr) = rudof_shacl(&["-r", "plantuml"]);
        assert!(success, "rudof failed: {stderr}");
        assert!(text.contains(r#"class ":Researcher""#), "{text}");
        assert!(text.contains("rdfs:label : xsd:string"), "{text}");
        assert!(text.contains(" : :birthPlace"), "{text}");
    }

    #[test]
    fn shapes_as_an_interactive_page() {
        let (success, text, stderr) = rudof_shacl(&["-r", "html", "--viz-engine", "jointjs"]);
        assert!(success, "rudof failed: {stderr}");
        assert!(text.starts_with("<!DOCTYPE html>"), "{text}");
        assert!(text.contains("/@joint/core@"), "{text}");
        assert!(text.contains(":Organization"), "{text}");
    }

    #[test]
    fn shapes_cannot_be_read_in_a_visual_format() {
        let (success, _, stderr) = rudof_shacl(&["-f", "svg"]);
        assert!(!success);
        assert!(stderr.contains("can only be written"), "{stderr}");
    }
}

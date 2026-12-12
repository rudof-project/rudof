//! `rudof data` draws property graph data with the visualization result formats.

#![cfg(not(target_family = "wasm"))]

use std::path::PathBuf;
use std::process::Command;

fn timbl() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/property_graphs/timbl.pg")
}

fn rudof_data(args: &[&str]) -> String {
    let home = tempfile::tempdir().expect("failed to create temp HOME");
    let data = timbl();
    let mut all = vec!["data", data.to_str().unwrap(), "--data-format", "pg"];
    all.extend_from_slice(args);
    let output = Command::new(env!("CARGO_BIN_EXE_rudof"))
        .args(&all)
        .env("HOME", home.path())
        .output()
        .expect("failed to run rudof");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "rudof failed: {stderr}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn pg_data_as_plantuml() {
        let text = rudof_data(&["-r", "plantuml"]);
        assert!(text.contains(r#"class "n2 : City, Metropolis""#), "{text}");
        assert!(text.contains(r#"class "r3 : employer""#), "{text}");
        assert!(text.contains("end: 1980\nstart: 1980"), "{text}");
    }

    #[test]
    fn pg_data_as_an_interactive_page() {
        let text = rudof_data(&["-r", "html", "--viz-engine", "jointjs"]);
        assert!(text.starts_with("<!DOCTYPE html>"), "{text}");
        assert!(text.contains("/@joint/core@"), "{text}");
        assert!(text.contains("n4 : Organization"), "{text}");
    }
}

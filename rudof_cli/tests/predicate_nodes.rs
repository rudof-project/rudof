//! The `--predicate-nodes` option of `rudof data`.

#![cfg(not(target_family = "wasm"))]

use std::process::{Command, Output};

/// `:p` has its own triple, and `:q` does not.
const DATA: &str = "prefix : <http://example.org/> :a :p :b ; :q :c . :p :range :D .";

/// Runs `rudof data -r plantuml` with the configuration `config`, if any.
fn rudof_data(config: Option<&str>, args: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.ttl"), DATA).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_rudof"));
    command
        .args(["data", "data.ttl", "-r", "plantuml"])
        .args(args)
        .current_dir(dir.path())
        .env("HOME", dir.path());
    if let Some(config) = config {
        std::fs::write(dir.path().join("config.toml"), config).unwrap();
        command.args(["-c", "config.toml"]);
    }
    command.output().unwrap()
}

/// The predicates that the diagram draws as nodes.
fn predicate_nodes(config: Option<&str>, args: &[&str]) -> Vec<&'static str> {
    let output = rudof_data(config, args);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let text = String::from_utf8(output.stdout).unwrap();
    let is_node = |name: &str| {
        text.lines()
            .any(|line| line.starts_with("label ") && line.contains(&format!("example.org/{name}")))
    };
    ["p", "q", "range"].into_iter().filter(|name| is_node(name)).collect()
}

const DESCRIBED: &str = "[rdf.visualization]\npredicate_nodes = \"described\"\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicates_are_labels_without_the_option() {
        assert!(predicate_nodes(None, &[]).is_empty());
        assert!(predicate_nodes(None, &["--predicate-nodes", "none"]).is_empty());
    }

    #[test]
    fn the_option_selects_the_predicates_that_are_nodes() {
        assert_eq!(
            predicate_nodes(None, &["--predicate-nodes", "all"]),
            ["p", "q", "range"]
        );
        assert_eq!(predicate_nodes(None, &["--predicate-nodes", "described"]), ["p"]);
    }

    #[test]
    fn the_option_goes_before_the_configuration() {
        assert_eq!(predicate_nodes(Some(DESCRIBED), &[]), ["p"]);
        assert!(predicate_nodes(Some(DESCRIBED), &["--predicate-nodes", "none"]).is_empty());
    }

    #[test]
    fn an_unknown_value_is_an_error() {
        let output = rudof_data(None, &["--predicate-nodes", "some"]);
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(error.contains("none, all, described"), "{error}");
    }
}

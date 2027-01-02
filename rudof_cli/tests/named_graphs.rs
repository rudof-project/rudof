//! Named graphs in `rudof data` and `rudof query`, and the warning of the commands that do not read them.

#![cfg(not(target_family = "wasm"))]

use std::path::Path;
use std::process::{Command, Output};

const PREFIX: &str = "PREFIX : <http://example.org/>";

fn rudof(args: &[&str]) -> Output {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/named_graphs");
    let home = tempfile::tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_rudof"))
        .args(args)
        .current_dir(folder)
        .env("HOME", home.path())
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn warns(output: &Output) -> bool {
    String::from_utf8_lossy(&output.stderr).contains("default graph")
}

fn query(query: &str) -> Vec<String> {
    let query = format!("{PREFIX} {query}");
    let output = rudof(&["query", "-t", "trig", "courses.trig", "-r", "csv", "-q", &query]);
    assert!(!warns(&output));
    stdout(&output).lines().skip(1).map(ToOwned::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_selects_the_graphs() {
        let rows = query("SELECT ?g { ?g :publishedBy :registry . GRAPH ?g { ?x :enrolledIn :cs101 } }");
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(query("SELECT ?x { ?x :enrolledIn ?y }").is_empty());
        assert_eq!(query("SELECT ?x FROM :autumn2024 { ?x :enrolledIn ?y }").len(), 1);
        assert_eq!(
            query("SELECT DISTINCT ?x FROM NAMED :spring2024 { GRAPH ?g { ?x :enrolledIn ?y } }").len(),
            2
        );
    }

    #[test]
    fn a_dataset_format_writes_all_the_graphs() {
        for format in ["nquads", "trig", "jsonld"] {
            let output = rudof(&["data", "-t", "trig", "courses.trig", "-r", format]);
            let text = stdout(&output);
            assert!(text.contains("cs101") && text.contains("math201"), "{format}: {text}");
            assert!(!warns(&output));
        }
    }

    #[test]
    fn a_graph_format_warns_about_the_named_graphs() {
        let output = rudof(&["data", "-t", "trig", "courses.trig", "-r", "turtle"]);
        let text = stdout(&output);
        assert!(text.contains("publishedBy") && !text.contains("cs101"), "{text}");
        assert!(warns(&output));
    }

    #[test]
    fn a_validation_warns_about_the_named_graphs() {
        let shapes = "@prefix : <http://example.org/> . @prefix sh: <http://www.w3.org/ns/shacl#> . \
                      :S a sh:NodeShape ; sh:targetSubjectsOf :name ; sh:property [ sh:path :age ; sh:minCount 1 ] .";
        let output = rudof(&["shacl-validate", "-t", "trig", "courses.trig", "-s", shapes]);
        assert!(warns(&output), "{}", String::from_utf8_lossy(&output.stderr));

        let schema = "PREFIX : <http://example.org/> :S { :publishedBy IRI }";
        let output = rudof(&[
            "shex-validate",
            "-t",
            "trig",
            "courses.trig",
            "-s",
            schema,
            "-n",
            ":spring2024",
            "-l",
            ":S",
        ]);
        assert!(warns(&output), "{}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn a_diagram_has_a_figure_for_each_named_graph() {
        let output = rudof(&["data", "-t", "trig", "courses.trig", "-r", "plantuml"]);
        let text = stdout(&output);
        assert_eq!(text.matches("<<named_graph>> as").count(), 2, "{text}");
        assert_eq!(text.matches("<<graph_name>> as").count(), 2, "{text}");
        assert!(text.contains("cs101") && text.contains("math201"), "{text}");
        assert!(!warns(&output));
    }
}

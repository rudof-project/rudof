//! End-to-end tests of `rudof infer`.

#[cfg(test)]
#[cfg(not(target_family = "wasm"))]
mod tests {
    use std::path::Path;
    use std::process::{Command, Output, Stdio};

    const DATA: &str = "PREFIX : <http://example.org/>
:alice :parent :bob .
:bob :parent :carol .
";

    const RULES: &str = "PREFIX : <http://example.org/>
RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
";

    const SHAPES: &str = r#"PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :parent ;
  sh:rule [ a sh:TripleRule ; sh:predicate :isParent ; sh:object true ] .
:Mothers a sh:RuleSet ; sh:hasRule :MotherRule .
:MotherRule a sh:TripleRule ; sh:subject :carol ; sh:predicate :isMother ; sh:object true .
"#;

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("data.ttl"), DATA).unwrap();
        std::fs::write(dir.path().join("rules.srl"), RULES).unwrap();
        std::fs::write(dir.path().join("shapes.ttl"), SHAPES).unwrap();
        dir
    }

    fn run(dir: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rudof"))
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .expect("failed to run rudof")
    }

    fn rudof_ok(dir: &Path, args: &[&str]) -> String {
        let output = run(dir, args);
        assert!(
            output.status.success(),
            "rudof failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn rudof_err(dir: &Path, args: &[&str]) -> String {
        let output = run(dir, args);
        assert!(!output.status.success(), "rudof succeeded unexpectedly");
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    #[test]
    fn infer_writes_the_inferred_triples_as_turtle() {
        let dir = fixture();
        let out = rudof_ok(dir.path(), &["infer", "data.ttl", "--rules", "rules.srl"]);
        assert!(out.contains(":alice :ancestor"), "{out}");
        assert!(out.contains(":carol"), "{out}");
        assert!(!out.contains(":parent"), "the data is not in the output: {out}");
    }

    #[test]
    fn infer_writes_n_triples() {
        let dir = fixture();
        let out = rudof_ok(dir.path(), &["infer", "data.ttl", "-R", "rules.srl", "-r", "ntriples"]);
        assert_eq!(out.lines().filter(|l| !l.trim().is_empty()).count(), 3, "{out}");
        assert!(out.contains("<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> ."));
    }

    #[test]
    fn infer_writes_formats_that_do_not_stream() {
        let dir = fixture();
        let out = rudof_ok(dir.path(), &["infer", "data.ttl", "-R", "rules.srl", "-r", "rdfxml"]);
        assert!(out.contains("rdf:RDF"), "{out}");
        assert!(out.contains("ancestor"), "{out}");
    }

    #[test]
    fn infer_writes_to_an_output_file() {
        let dir = fixture();
        rudof_ok(
            dir.path(),
            &["infer", "data.ttl", "-R", "rules.srl", "-r", "ntriples", "-o", "out.nt"],
        );
        let out = std::fs::read_to_string(dir.path().join("out.nt")).unwrap();
        assert_eq!(out.lines().count(), 3, "{out}");
    }

    #[test]
    fn infer_takes_the_rules_format_and_the_strategy() {
        let dir = fixture();
        let out = rudof_ok(
            dir.path(),
            &[
                "infer",
                "data.ttl",
                "-R",
                "rules.srl",
                "--rules-format",
                "srl",
                "--inference-strategy",
                "naive",
            ],
        );
        assert!(out.contains(":ancestor"), "{out}");
    }

    #[test]
    fn infer_rejects_an_unknown_strategy() {
        let dir = fixture();
        let err = rudof_err(
            dir.path(),
            &["infer", "data.ttl", "-R", "rules.srl", "--strategy", "fast"],
        );
        assert!(err.contains("naive"), "{err}");
    }

    #[test]
    fn infer_needs_rules() {
        let dir = fixture();
        let err = rudof_err(dir.path(), &["infer", "data.ttl"]);
        assert!(err.contains("No rules loaded"), "{err}");
    }

    #[test]
    fn infer_reports_the_errors_of_the_rules() {
        let dir = fixture();
        std::fs::write(dir.path().join("bad.srl"), "RULE { ?x").unwrap();
        let err = rudof_err(dir.path(), &["infer", "data.ttl", "-R", "bad.srl"]);
        assert!(err.contains("Failed to parse the rules"), "{err}");
    }

    #[test]
    fn infer_reports_an_endpoint_that_rejects_the_triples() {
        let dir = fixture();
        let err = rudof_err(
            dir.path(),
            &[
                "infer",
                "data.ttl",
                "-R",
                "rules.srl",
                "--result-endpoint",
                "http://127.0.0.1:9/sparql",
            ],
        );
        assert!(err.contains("Failed to write the inferred triples"), "{err}");
    }

    #[test]
    fn infer_in_the_shell_reuses_the_loaded_data_and_rules() {
        let dir = fixture();
        let home = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_rudof"))
            .arg("shell")
            .current_dir(dir.path())
            .env("HOME", home.path())
            .env_remove("FORCE_COLOR")
            .env_remove("CLICOLOR_FORCE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"infer data.ttl -R rules.srl -r ntriples\ninfer -r ntriples\nreset rules\ninfer\nexit\n")
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let inferred = stdout.matches("<http://example.org/ancestor>").count();
        assert_eq!(inferred, 6, "two inferences of three triples each: {stdout}");
        assert!(stdout.contains("Reset: rules."), "{stdout}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stdout.contains("No rules loaded") || stderr.contains("No rules loaded"),
            "{stdout}{stderr}"
        );
    }

    #[test]
    fn infer_runs_the_shacl_rules_of_a_shapes_graph() {
        let dir = fixture();
        let out = rudof_ok(
            dir.path(),
            &["infer", "data.ttl", "--shapes", "shapes.ttl", "-r", "ntriples"],
        );
        let mut lines: Vec<&str> = out.lines().collect();
        lines.sort_unstable();
        assert_eq!(
            lines,
            vec![
                "<http://example.org/alice> <http://example.org/isParent> \"true\"^^<http://www.w3.org/2001/XMLSchema#boolean> .",
                "<http://example.org/bob> <http://example.org/isParent> \"true\"^^<http://www.w3.org/2001/XMLSchema#boolean> .",
                "<http://example.org/carol> <http://example.org/isMother> \"true\"^^<http://www.w3.org/2001/XMLSchema#boolean> .",
            ],
            "{out}"
        );
    }

    #[test]
    fn infer_runs_a_shacl_rule_set() {
        let dir = fixture();
        let out = rudof_ok(
            dir.path(),
            &[
                "infer",
                "data.ttl",
                "--shapes",
                "shapes.ttl",
                "--rule-set",
                ":Mothers",
                "-r",
                "ntriples",
            ],
        );
        assert_eq!(out.lines().count(), 1, "{out}");
        assert!(out.contains("isMother"), "{out}");
    }

    #[test]
    fn infer_takes_either_rules_or_shapes() {
        let dir = fixture();
        let err = rudof_err(
            dir.path(),
            &["infer", "data.ttl", "--rules", "rules.srl", "--shapes", "shapes.ttl"],
        );
        assert!(err.contains("cannot be used with"), "{err}");
    }

    #[test]
    fn infer_in_the_shell_runs_the_shacl_rules_of_the_loaded_shapes() {
        let dir = fixture();
        let home = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_rudof"))
            .arg("shell")
            .current_dir(dir.path())
            .env("HOME", home.path())
            .env_remove("FORCE_COLOR")
            .env_remove("CLICOLOR_FORCE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"data data.ttl\nshacl -s shapes.ttl\ninfer --shacl -r ntriples\ninfer --rule-set :Mothers -r ntriples\nexit\n")
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout.matches("<http://example.org/isParent>").count(), 2, "{stdout}");
        assert_eq!(stdout.matches("<http://example.org/isMother>").count(), 2, "{stdout}");
    }

    #[test]
    fn infer_takes_either_rules_or_shacl() {
        let dir = fixture();
        let err = rudof_err(dir.path(), &["infer", "data.ttl", "--rules", "rules.srl", "--shacl"]);
        assert!(err.contains("cannot be used with"), "{err}");
    }
}

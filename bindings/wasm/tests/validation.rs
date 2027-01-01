//! Runs natively with `cargo test -p rudof_wasm`, and on `wasm` with
//! `wasm-bindgen-test-runner` as the cargo runner (see the crate README).

#[cfg(test)]
mod tests {

    #[cfg(target_family = "wasm")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use rudof_wasm::{QueryResults, Session, ShExValidationReport, validate_shacl, validate_shex};
    use std::str::FromStr;

    const DATA: &str = r#"
prefix : <http://example.org/>
:alice :name "Alice" ; :age 23 .
:bob   :name "Bob"   ; :age "unknown" .
"#;

    const SHEX_SCHEMA: &str = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :age xsd:integer }
"#;

    const SHACL_SHAPES: &str = r#"
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :name ;
  sh:property [ sh:path :age ; sh:datatype xsd:integer ] .
"#;

    /// A SHACL-SPARQL constraint (`sh:sparql`), which needs a SPARQL engine over
    /// the data even when the core constraints are validated natively.
    const SHACL_SPARQL_SHAPES: &str = r#"
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
:AdultShape a sh:NodeShape ;
  sh:targetNode :alice, :carol ;
  sh:sparql [
    sh:message "Must be at least 18 years old" ;
    sh:select """
      PREFIX : <http://example.org/>
      SELECT $this WHERE { $this :age ?age . FILTER (?age < 18) }
    """
  ] .
"#;

    const AGES: &str = r#"
prefix : <http://example.org/>
:alice :age 23 .
:carol :age 12 .
"#;

    fn status_of(report: &ShExValidationReport, node: &str) -> String {
        report
            .entries
            .iter()
            .find(|e| e.node == node)
            .unwrap_or_else(|| panic!("no result for {node} in {report:?}"))
            .status
            .clone()
    }

    // One-shot validation

    #[test]
    fn shex_conformant_node() {
        let report = validate_shex(DATA, SHEX_SCHEMA, ":alice@:Person", None, None).unwrap();
        assert!(report.conforms);
        assert!(report.violations.is_empty());
        assert_eq!(status_of(&report, "http://example.org/alice"), "conformant");
    }

    #[test]
    fn shex_mixed_nodes() {
        let report = validate_shex(DATA, SHEX_SCHEMA, ":alice@:Person, :bob@:Person", None, None).unwrap();
        assert!(!report.conforms);
        assert_eq!(report.entries.len(), 2);
        assert_eq!(status_of(&report, "http://example.org/alice"), "conformant");
        assert_eq!(status_of(&report, "http://example.org/bob"), "nonconformant");
        assert_eq!(report.violations.len(), 1);
        assert_eq!(report.violations[0].node, "http://example.org/bob");
    }

    #[test]
    fn shex_with_base_and_ntriples() {
        let data = r#"<http://example.org/carol> <http://example.org/name> "Carol" .
<http://example.org/carol> <http://example.org/age> "30"^^<http://www.w3.org/2001/XMLSchema#integer> .
"#;
        let schema = r#"prefix xsd: <http://www.w3.org/2001/XMLSchema#>
<Person> { <name> xsd:string ; <age> xsd:integer }"#;
        let report = validate_shex(
            data,
            schema,
            "<carol>@<Person>",
            Some("ntriples"),
            Some("http://example.org/"),
        )
        .unwrap();
        assert!(report.conforms, "{report:?}");
    }

    #[test]
    fn shex_query_node_selectors() {
        let shapemaps = [
            r#"SPARQL "PREFIX : <http://example.org/> SELECT ?p WHERE { ?p :name ?n }"@:Person"#,
            "{FOCUS :name _}@:Person",
        ];
        for shapemap in shapemaps {
            let report = validate_shex(DATA, SHEX_SCHEMA, shapemap, None, None).unwrap();
            assert_eq!(report.entries.len(), 2, "{shapemap}: {report:?}");
            assert_eq!(status_of(&report, "http://example.org/alice"), "conformant");
            assert_eq!(status_of(&report, "http://example.org/bob"), "nonconformant");
        }
    }

    #[test]
    fn shacl_conformant_data() {
        let data = r#"prefix : <http://example.org/>
    :alice :name "Alice" ; :age 23 ."#;
        let report = validate_shacl(data, SHACL_SHAPES, None, None, None, None).unwrap();
        assert!(report.conforms);
        assert!(report.entries.is_empty());
    }

    #[test]
    fn shacl_violation() {
        for mode in ["native", "sparql"] {
            let report = validate_shacl(DATA, SHACL_SHAPES, None, None, None, Some(mode)).unwrap();
            assert!(!report.conforms, "{mode}");
            assert_eq!(report.entries.len(), 1, "{mode}: {report:?}");
            let entry = &report.entries[0];
            assert_eq!(entry.focus_node, "http://example.org/bob");
            assert_eq!(entry.path.as_deref(), Some("http://example.org/age"));
            assert!(entry.severity.contains("Violation"), "{entry:?}");
            assert_eq!(report.violations, report.entries);
        }
    }

    #[test]
    fn shacl_sparql_constraint() {
        for mode in ["native", "sparql"] {
            let report = validate_shacl(AGES, SHACL_SPARQL_SHAPES, None, None, None, Some(mode)).unwrap();
            assert!(!report.conforms, "{mode}");
            assert_eq!(report.entries.len(), 1, "{mode}: {report:?}");
            let entry = &report.entries[0];
            assert_eq!(entry.focus_node, "http://example.org/carol");
            assert_eq!(entry.messages[0].text, "Must be at least 18 years old");
            assert_eq!(entry.messages[0].lang, None);
        }
    }

    // Errors

    #[test]
    fn errors_have_categories() {
        let err = validate_shex(DATA, "this is not ShEx", ":alice@:Person", None, None).unwrap_err();
        assert_eq!(err.name(), "ShExError", "{err}");

        let err = validate_shacl(DATA, SHACL_SHAPES, Some("no-such-format"), None, None, None).unwrap_err();
        assert_eq!(err.name(), "RangeError", "{err}");
        assert!(err.message().contains("no-such-format"), "{err}");

        let err = validate_shacl(DATA, SHACL_SHAPES, None, None, None, Some("magic")).unwrap_err();
        assert_eq!(err.name(), "RangeError", "{err}");

        let err = validate_shex("this is not RDF", SHEX_SCHEMA, ":alice@:Person", None, None).unwrap_err();
        assert_eq!(err.name(), "DataError", "{err}");
    }

    // Sessions

    #[test]
    fn session_shex_reports_the_triples_read() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        rudof.read_shapemap(":alice@:Person", None, None, None).unwrap();

        let report = rudof.validate_shex(true, Some("ntriples"), false).unwrap();
        assert!(report.conforms);
        assert_eq!(report.triples_read, Some(2));
        assert_eq!(report.distinct_triples_read, Some(2));
        let triples = report.read_triples.unwrap();
        assert!(
            triples.contains(r#"<http://example.org/alice> <http://example.org/name> "Alice" ."#),
            "{triples}"
        );
        assert!(!triples.contains("bob"), "{triples}");

        let report = rudof.validate_shex(false, None, false).unwrap();
        assert_eq!(report.triples_read, None);
    }

    #[test]
    fn session_shex_reports_the_valid_and_invalid_subgraphs() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        rudof
            .read_shapemap(":alice@:Person, :bob@:Person", None, None, None)
            .unwrap();

        let report = rudof.validate_shex(false, Some("ntriples"), true).unwrap();
        assert!(!report.conforms);
        assert_eq!(report.triples_read, None);
        assert_eq!(report.valid_triples, Some(2));
        assert_eq!(report.invalid_triples, Some(2));
        let valid = report.valid_subgraph.unwrap();
        assert!(
            valid.contains(r#"<http://example.org/alice> <http://example.org/name> "Alice" ."#),
            "{valid}"
        );
        assert!(!valid.contains("bob"), "{valid}");
        let invalid = report.invalid_subgraph.unwrap();
        assert!(
            invalid.contains(r#"<http://example.org/bob> <http://example.org/age> "unknown" ."#),
            "{invalid}"
        );
        assert!(!invalid.contains("alice"), "{invalid}");

        let report = rudof.validate_shex(false, None, false).unwrap();
        assert_eq!(report.valid_subgraph, None);
        assert_eq!(report.invalid_triples, None);
    }

    #[test]
    fn session_shex_workflow() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        rudof
            .read_shapemap(":alice@:Person, :bob@:Person", None, None, None)
            .unwrap();

        let report = rudof.validate_shex(false, None, false).unwrap();
        assert!(!report.conforms);
        assert_eq!(report.entries.len(), 2);

        let schema = rudof.serialize_current_shex(Some("shexj"), None, None).unwrap();
        assert!(schema.contains("\"type\""), "{schema}");
        let shapemap = rudof.serialize_shapemap(None).unwrap();
        assert!(shapemap.contains("alice"), "{shapemap}");
        let results = rudof.serialize_shex_validation_results(Some("compact"), None).unwrap();
        assert!(results.contains("bob"), "{results}");
        for format in ["details", "json", "csv"] {
            let results = rudof.serialize_shex_validation_results(Some(format), None).unwrap();
            assert!(results.contains("bob"), "{format}: {results}");
        }
        // RDF formats are not implemented for ShEx results: an error, not a panic
        // (which would abort the wasm module).
        let err = rudof
            .serialize_shex_validation_results(Some("turtle"), None)
            .unwrap_err();
        assert!(err.to_string().contains("turtle"), "{err}");

        // Validating again with another ShapeMap reuses the data and schema.
        rudof.reset_shapemap();
        rudof.read_shapemap(":alice@:Person", None, None, None).unwrap();
        assert!(rudof.validate_shex(false, None, false).unwrap().conforms);
    }

    #[test]
    fn session_shacl_fetch_strategy() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shacl(Some(SHACL_SHAPES), None, None, None).unwrap();
        // The fetch strategy only changes how an endpoint's data is fetched:
        // over data in memory, every strategy gives the same report.
        let expected = rudof.validate_shacl(None, None, false, None, false).unwrap().conforms;
        for strategy in ["on-demand", "by-shape", "BY-SHAPE"] {
            assert_eq!(
                rudof
                    .validate_shacl(None, Some(strategy), false, None, false)
                    .unwrap()
                    .conforms,
                expected,
                "{strategy}"
            );
        }
        assert!(
            rudof
                .validate_shacl(None, Some("everything"), false, None, false)
                .is_err()
        );
    }

    #[test]
    fn session_shacl_reports_the_triples_read() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shacl(Some(SHACL_SHAPES), None, None, None).unwrap();

        let report = rudof.validate_shacl(None, None, true, Some("ntriples"), false).unwrap();
        assert!(!report.conforms);
        // :name for the targets, then :age for each of them.
        assert_eq!(report.distinct_triples_read, Some(4));
        assert!(report.triples_read.unwrap() >= 4);
        let triples = report.read_triples.unwrap();
        assert!(
            triples.contains(r#"<http://example.org/bob> <http://example.org/age> "unknown" ."#),
            "{triples}"
        );

        let report = rudof.validate_shacl(None, None, false, None, false).unwrap();
        assert_eq!(report.triples_read, None);
        assert!(rudof.validate_shacl(Some("sparql"), None, true, None, false).is_err());
    }

    #[test]
    fn session_shacl_reports_the_valid_and_invalid_subgraphs() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shacl(Some(SHACL_SHAPES), None, None, None).unwrap();

        let report = rudof.validate_shacl(None, None, true, Some("ntriples"), true).unwrap();
        assert!(!report.conforms);
        assert_eq!(report.distinct_triples_read, Some(4));
        // :alice conforms: the :name triple that makes her a target and her :age
        assert_eq!(report.valid_triples, Some(2));
        assert_eq!(report.invalid_triples, Some(2));
        let valid = report.valid_subgraph.unwrap();
        assert!(
            valid.contains(r#"<http://example.org/alice> <http://example.org/name> "Alice" ."#),
            "{valid}"
        );
        assert!(!valid.contains("bob"), "{valid}");
        let invalid = report.invalid_subgraph.unwrap();
        assert!(
            invalid.contains(r#"<http://example.org/bob> <http://example.org/age> "unknown" ."#),
            "{invalid}"
        );
        assert!(!invalid.contains("alice"), "{invalid}");

        // The report is the same with and without the subgraphs
        let plain = rudof.validate_shacl(None, None, false, None, false).unwrap();
        assert_eq!(plain.entries, report.entries);
        assert_eq!(plain.valid_subgraph, None);
        // The SPARQL engine reads the data through queries, not triples
        assert!(rudof.validate_shacl(Some("sparql"), None, false, None, true).is_err());
    }

    #[test]
    fn session_shacl_workflow() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shacl(Some(SHACL_SHAPES), None, None, None).unwrap();
        assert!(!rudof.validate_shacl(None, None, false, None, false).unwrap().conforms);

        let shapes = rudof.serialize_shacl(Some("ntriples"), None).unwrap();
        assert!(shapes.contains("http://www.w3.org/ns/shacl#datatype"), "{shapes}");
        let diagram = rudof.serialize_shacl(Some("plantuml"), None).unwrap();
        assert!(diagram.contains("@startuml"), "{diagram}");
        let page = rudof.serialize_shacl(Some("html"), Some("cytoscape")).unwrap();
        assert!(page.contains("/cytoscape@"), "{page}");
        assert!(rudof.read_shacl(Some(SHACL_SHAPES), Some("svg"), None, None).is_err());
        let results = rudof.serialize_shacl_validation_results(Some("turtle"), None).unwrap();
        assert!(results.contains("ValidationReport"), "{results}");
        // Tables have no terminal colors or hyperlinks (ANSI escape codes) on wasm,
        // where they would show up as stray characters in web pages.
        for format in ["compact", "details"] {
            let table = rudof.serialize_shacl_validation_results(Some(format), None).unwrap();
            assert!(table.contains("Violation"), "{format}: {table}");
            if cfg!(target_family = "wasm") {
                assert!(!table.contains('\x1b'), "{format}: {table:?}");
            }
        }
        let results = rudof.serialize_shacl_validation_results(Some("minimal"), None).unwrap();
        assert!(results.contains("1 violations"), "{results}");
        // JSON is not implemented for SHACL results: an error, not a panic.
        let err = rudof
            .serialize_shacl_validation_results(Some("json"), None)
            .unwrap_err();
        assert!(err.to_string().contains("json"), "{err}");

        // Fixing the data makes it conform.
        rudof.reset_data();
        rudof
            .read_data(
                r#"<http://example.org/bob> <http://example.org/name> "Bob" ."#,
                Some("ntriples"),
                None,
                None,
                None,
            )
            .unwrap();
        assert!(
            rudof
                .validate_shacl(Some("sparql"), None, false, None, false)
                .unwrap()
                .conforms
        );
    }

    #[test]
    fn session_shacl_shapes_from_data() {
        let mut rudof = Session::new(None);
        rudof
            .read_data(&format!("{DATA}\n{SHACL_SHAPES}"), None, None, None, None)
            .unwrap();
        rudof.read_shacl(None, None, None, None).unwrap();
        let report = rudof.validate_shacl(None, None, false, None, false).unwrap();
        assert_eq!(report.entries.len(), 1, "{report:?}");
    }

    #[test]
    fn session_merges_data() {
        let mut rudof = Session::new(None);
        rudof
            .read_data(
                r#"<http://example.org/a> <http://example.org/p> "1" ."#,
                Some("ntriples"),
                None,
                None,
                None,
            )
            .unwrap();
        rudof
            .read_data(
                r#"<http://example.org/b> <http://example.org/p> "2" ."#,
                Some("ntriples"),
                None,
                None,
                Some(true),
            )
            .unwrap();
        let data = rudof.serialize_data(Some("ntriples"), None, None).unwrap();
        assert!(
            data.contains("http://example.org/a") && data.contains("http://example.org/b"),
            "{data}"
        );
    }

    #[test]
    fn session_sparql_queries() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();

        rudof
            .read_query(
                "PREFIX : <http://example.org/> SELECT ?name WHERE { ?p :name ?name } ORDER BY ?name",
                None,
            )
            .unwrap();
        match rudof.run_query().unwrap() {
            QueryResults::Select { variables, rows } => {
                assert_eq!(variables.len(), 1, "{variables:?}");
                assert!(variables[0].contains("name"), "{variables:?}");
                assert_eq!(rows.len(), 2, "{rows:?}");
                assert!(rows[0][0].as_deref().unwrap().contains("Alice"), "{rows:?}");
            },
            other => panic!("expected SELECT results, got {other:?}"),
        }
        assert!(!rudof.serialize_query_results(None).unwrap().is_empty());

        rudof.reset_query();
        rudof
            .read_query("PREFIX : <http://example.org/> ASK { :bob :age ?a }", None)
            .unwrap();
        assert_eq!(rudof.run_query().unwrap(), QueryResults::Ask { boolean: true });

        rudof.reset_query();
        rudof
            .read_query(
                "PREFIX : <http://example.org/> CONSTRUCT { ?p a :Person } WHERE { ?p :name ?n }",
                None,
            )
            .unwrap();
        match rudof.run_query().unwrap() {
            QueryResults::Graph { graph } => assert!(graph.contains("Person"), "{graph}"),
            other => panic!("expected a graph, got {other:?}"),
        }

        rudof.reset_query();
        rudof.read_query("DESCRIBE <http://example.org/bob>", None).unwrap();
        match rudof.run_query().unwrap() {
            QueryResults::Graph { graph } => assert!(graph.contains("Bob"), "{graph}"),
            other => panic!("expected a graph, got {other:?}"),
        }
    }

    #[test]
    fn session_prefixes() {
        let mut rudof = Session::new(None);
        rudof.add_prefix("ex", "http://example.org/").unwrap();
        assert!(
            rudof
                .prefixes()
                .contains(&("ex".to_owned(), "http://example.org/".to_owned()))
        );
        rudof.rename_prefix("ex", "example").unwrap();
        assert!(rudof.prefixes().iter().any(|(alias, _)| alias == "example"));
        rudof.remove_prefix("example").unwrap();
        assert!(!rudof.prefixes().iter().any(|(alias, _)| alias == "example"));
    }

    #[test]
    fn session_errors_without_loaded_state() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        let err = rudof.validate_shex(false, None, false).unwrap_err();
        assert_eq!(err.name(), "ShExError", "{err}");
        rudof.reset_all();
        assert!(rudof.validate_shacl(None, None, false, None, false).is_err());
    }

    #[test]
    fn session_version() {
        assert!(!Session::new(None).version().is_empty());
    }

    #[test]
    fn session_converts_between_rdf_formats() {
        let mut rudof = Session::new(None);
        rudof
            .read_data(
                r#"prefix : <http://example.org/>
:alice :name "Alice"@en ; :age 23 ; :knows [ :name "Carol" ] ."#,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        let ntriples = rudof.serialize_data(Some("ntriples"), None, None).unwrap();
        assert_eq!(ntriples.lines().count(), 4, "{ntriples}");

        // Every RDF format can be written and read back, with the same triples.
        for format in ["turtle", "ntriples", "rdfxml", "jsonld", "trig", "n3", "nquads"] {
            let serialized = rudof.serialize_data(Some(format), None, None).unwrap();
            let mut other = Session::new(None);
            other.read_data(&serialized, Some(format), None, None, None).unwrap();
            let again = other.serialize_data(Some("ntriples"), None, None).unwrap();
            assert_eq!(again.lines().count(), 4, "{format}:\n{serialized}\n{again}");
        }
    }

    // HTML data: rudof validates the RDF of the microdata, RDFa and JSON-LD in the page.

    const HTML: &str = r##"<div itemscope itemid="#alice" itemtype="http://schema.org/Person">
      <span itemprop="name">Alice</span> <data itemprop="age" value="23">23</data>
    </div>
    <div itemscope itemid="#bob" itemtype="http://schema.org/Person">
      <span itemprop="name">Bob</span> <span itemprop="age">unknown</span>
    </div>"##;

    const HTML_SCHEMA: &str = r#"
    prefix schema: <http://schema.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>
    <Person> { schema:name xsd:string ; schema:age xsd:integer }
    "#;

    #[test]
    fn shex_validation_of_html_data() {
        let report = validate_shex(
            HTML,
            HTML_SCHEMA,
            "<#alice>@<Person>, <#bob>@<Person>",
            Some("html"),
            Some("http://example.org/people"),
        )
        .unwrap();
        assert_eq!(status_of(&report, "http://example.org/people#alice"), "conformant");
        assert_eq!(status_of(&report, "http://example.org/people#bob"), "nonconformant");
    }

    /// `[rdf] html_extraction` in the configuration selects the RDF of HTML data.
    #[test]
    fn html_extraction_from_the_configuration() {
        let mixed = r##"<div itemscope itemid="#alice" itemtype="http://schema.org/Person">
          <span itemprop="name">Alice</span></div>
          <div resource="#bob" typeof="http://schema.org/Person">
          <span property="http://schema.org/name">Bob</span></div>"##;
        let toml = "base_iri = \"http://example.org/people\"\n[rdf]\nhtml_extraction = \"rdfa\"";
        let mut session = Session::new(Some(rudof_lib::RudofConfig::from_str(toml).unwrap()));
        session.read_data(mixed, Some("html"), None, None, None).unwrap();
        let ntriples = session.serialize_data(Some("ntriples"), None, None).unwrap();
        assert!(ntriples.contains("people#bob"), "{ntriples}");
        assert!(!ntriples.contains("people#alice"), "{ntriples}");
    }
}

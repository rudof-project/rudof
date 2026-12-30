//! Tests of `sh:values` and `sh:defaultValue`, which add value nodes to a property shape.

#![cfg(not(target_family = "wasm"))]

use crate::ir::IRSchema;
use crate::rdf::{ShaclParser, ShaclWriter};
use crate::validator::processor::{DataValidation, ShaclProcessor};
use crate::validator::report::ValidationReport;
use crate::validator::{ShaclConfig, ShaclValidationMode};
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use sparql_service::RdfData;

const PREFIXES: &str = "prefix sh: <http://www.w3.org/ns/shacl#>
prefix shnex: <http://www.w3.org/ns/shacl-node-expr#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix : <http://example.org/>
";

fn compile(graph: &str) -> Result<IRSchema, String> {
    let rdf = RdfData::from_str(
        &format!("{PREFIXES}{graph}"),
        &RDFFormat::Turtle,
        None,
        &ReaderMode::Strict,
    )
    .map_err(|e| e.to_string())?;
    let schema = ShaclParser::new(rdf).parse().map_err(|e| e.to_string())?;
    IRSchema::try_from(schema).map_err(|e| e.to_string())
}

/// Validates `graph`, which holds the shapes and the data, in `mode`.
fn validate_in(graph: &str, mode: ShaclValidationMode) -> ValidationReport {
    let rdf = RdfData::from_str(
        &format!("{PREFIXES}{graph}"),
        &RDFFormat::Turtle,
        None,
        &ReaderMode::Strict,
    )
    .unwrap();
    let schema = compile(graph).unwrap();
    let mut validator: DataValidation = rdf.into();
    validator.validate(&schema, &mode, &ShaclConfig::default()).unwrap()
}

/// The focus nodes with a violation, sorted, after checking that both modes agree.
fn failing(graph: &str) -> Vec<String> {
    let mut by_mode = [ShaclValidationMode::Native, ShaclValidationMode::Sparql].map(|mode| {
        let mut nodes: Vec<String> = validate_in(graph, mode)
            .results()
            .iter()
            .map(|r| r.focus_node().to_string())
            .collect();
        nodes.sort();
        nodes
    });
    assert_eq!(by_mode[0], by_mode[1], "the native and SPARQL modes disagree");
    std::mem::take(&mut by_mode[0])
}

#[test]
fn values_add_the_output_nodes_of_the_expression() {
    let graph = r#"
:S sh:targetNode :a ; sh:path :fullName ; sh:values "John Muir" ; sh:hasValue "John Muir" ; sh:maxCount 1 .
"#;
    assert_eq!(failing(graph), Vec::<String>::new());
}

#[test]
fn values_are_added_to_the_values_of_the_path() {
    let graph = r#"
:S sh:targetNode :a ; sh:path :p ; sh:values "x" ; sh:maxCount 1 .
:a :p "y" .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/a"]);
}

#[test]
fn values_can_read_the_focus_node() {
    let graph = r#"
:S sh:targetNode :a, :b ; sh:path :name ; sh:values [ shnex:pathValues :label ] ; sh:minCount 1 .
:a :label "A" .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/b"]);
}

const TARGET_QUERY: &str = r#"
:S sh:targetNode [ sh:select "SELECT ?person WHERE { ?person <http://example.org/age> ?age FILTER (?age < 18) }" ] ;
  sh:path :license ; sh:maxCount 0 .
:a :age 17 ; :license 1 .
:b :age 48 ; :license 2 .
"#;

#[test]
fn a_query_without_this_can_give_the_target_nodes() {
    assert_eq!(failing(TARGET_QUERY), vec!["http://example.org/a"]);
}

#[test]
fn a_query_with_this_cannot_give_the_target_nodes() {
    for this in ["$this", "?this"] {
        let graph = TARGET_QUERY.replace("?person", this);
        let schema = compile(&graph).unwrap();
        let data = RdfData::from_str(PREFIXES, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        let mut validator: DataValidation = data.into();
        let result = validator.validate(&schema, &ShaclValidationMode::Native, &ShaclConfig::default());
        assert!(result.is_err(), "{this}");
    }
}

#[test]
fn the_default_value_is_used_when_there_are_no_other_values() {
    let graph = r#"
:S sh:targetNode :a, :b ; sh:path :p ; sh:defaultValue "d" ; sh:hasValue "d" .
:b :p "e" .
"#;
    // :a has no value for :p, so it gets the default value. :b has its own value.
    assert_eq!(failing(graph), vec!["http://example.org/b"]);
}

#[test]
fn the_default_value_is_not_used_when_sh_values_gives_nodes() {
    let graph = r#"
:S sh:targetNode :a ; sh:path :p ; sh:values "x" ; sh:defaultValue "d" ; sh:hasValue "d" .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/a"]);
}

#[test]
fn the_default_value_is_used_when_sh_values_gives_no_nodes() {
    let graph = r#"
:S sh:targetNode :a ; sh:path :p ; sh:values [ shnex:pathValues :missing ] ; sh:defaultValue "d" ; sh:hasValue "d" .
"#;
    assert_eq!(failing(graph), Vec::<String>::new());
}

#[test]
fn values_need_a_predicate_path() {
    for property in ["sh:values", "sh:defaultValue"] {
        let graph = format!(":S sh:targetNode :a ; sh:path ( :p :q ) ; {property} \"x\" .\n");
        let error = compile(&graph).unwrap_err();
        assert!(error.contains("predicate path"), "{property}: {error}");
    }
}

#[test]
fn a_property_shape_has_at_most_one_value_for_sh_values() {
    for property in ["sh:values", "sh:defaultValue"] {
        let graph = format!(":S sh:targetNode :a ; sh:path :p ; {property} \"x\", \"y\" .\n");
        let error = compile(&graph).unwrap_err();
        assert!(error.contains(&property[3..]), "{property}: {error}");
    }
}

#[test]
fn a_select_expression_binds_this_to_the_focus_node() {
    let graph = r#"
:S sh:targetNode :a, :b ; sh:path :fullName ;
  sh:values [ sh:select "SELECT ?full WHERE { $this <http://example.org/first> ?f ; <http://example.org/last> ?l . BIND (CONCAT(?f, ' ', ?l) AS ?full) }" ] ;
  sh:hasValue "John Muir" .
:a :first "John" ; :last "Muir" .
:b :first "Ada" ; :last "Lovelace" .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/b"]);
}

#[test]
fn a_select_expression_binds_this_in_a_subquery() {
    let graph = r#"
:S sh:targetNode :a, :b ; sh:path :total ;
  sh:values [ sh:select "SELECT ?n WHERE { { SELECT (COUNT(?v) AS ?n) WHERE { $this <http://example.org/p> ?v } } }" ] ;
  sh:hasValue 2 .
:a :p 1 , 2 .
:b :p 1 .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/b"]);
}

#[test]
fn a_select_expression_uses_its_prefixes() {
    let graph = r#"
:S sh:targetNode :a ; sh:path :copy ;
  sh:values [ sh:prefixes :ontology ; sh:select "SELECT ?v WHERE { $this ex:p ?v }" ] ;
  sh:hasValue "v" .
:ontology sh:declare [ sh:prefix "ex" ; sh:namespace "http://example.org/"^^xsd:anyURI ] .
:a :p "v" .
"#;
    assert_eq!(failing(graph), Vec::<String>::new());
}

#[test]
fn a_select_expression_projects_exactly_one_variable() {
    let graph = r#"
:S sh:targetNode :a ; sh:path :p ; sh:values [ sh:select "SELECT ?x ?y WHERE { BIND (1 AS ?x) BIND (2 AS ?y) }" ] .
"#;
    let rdf = RdfData::from_str(
        &format!("{PREFIXES}{graph}"),
        &RDFFormat::Turtle,
        None,
        &ReaderMode::Strict,
    )
    .unwrap();
    let schema = compile(graph).unwrap();
    let mut validator: DataValidation = rdf.into();
    let error = validator
        .validate(&schema, &ShaclValidationMode::Native, &ShaclConfig::default())
        .unwrap_err();
    assert!(error.to_string().contains("one variable"), "{error}");
}

#[test]
fn a_sparql_expr_expression_computes_one_value() {
    let graph = r#"
:S sh:targetNode :Valid, :Invalid ; sh:path :uriLength ;
  sh:values [ sh:sparqlExpr "STRLEN(STR($this))" ] ;
  sh:datatype xsd:integer ;
  sh:hasValue 24 .
"#;
    // <http://example.org/Valid> has 24 characters
    assert_eq!(failing(graph), vec!["http://example.org/Invalid"]);
}

#[test]
fn values_and_default_value_are_written_back() {
    let graph = r#"
:S sh:targetNode :a, :b ; sh:path :p ; sh:minCount 1 ;
  sh:values [ shnex:pathValues :q ] ;
  sh:defaultValue [ sh:prefixes :ontology ; sh:sparqlExpr "ex:d" ] .
:ontology sh:declare [ sh:prefix "ex" ; sh:namespace "http://example.org/"^^xsd:anyURI ] .
"#;
    let schema = compile(graph).unwrap();
    let mut writer = ShaclWriter::<OxigraphInMemory>::new();
    writer.register(&schema).unwrap();
    let mut out = Vec::new();
    writer.serialize(&RDFFormat::NTriples, &mut out).unwrap();
    let written = String::from_utf8(out).unwrap();
    assert!(written.contains("<http://www.w3.org/ns/shacl#values>"), "{written}");
    assert!(
        written.contains("<http://www.w3.org/ns/shacl#defaultValue>"),
        "{written}"
    );

    // :a gets a value from sh:values, and :b gets the default value, so both have one.
    let again = RdfData::from_str(&written, &RDFFormat::NTriples, None, &ReaderMode::Strict).unwrap();
    let schema = IRSchema::try_from(ShaclParser::new(again).parse().unwrap()).unwrap();
    let data = RdfData::from_str(
        &format!("{PREFIXES}:a :q \"q\" ."),
        &RDFFormat::Turtle,
        None,
        &ReaderMode::Strict,
    )
    .unwrap();
    let mut validator: DataValidation = data.into();
    let report = validator
        .validate(&schema, &ShaclValidationMode::Native, &ShaclConfig::default())
        .unwrap();
    assert!(report.conforms(), "{:?}", report.results());
}

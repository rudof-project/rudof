//! Tests of `sh:ShapeClass`, a node shape that is also a class, so it targets its instances.

#![cfg(not(target_family = "wasm"))]

use crate::ir::IRSchema;
use crate::rdf::{ShaclParser, ShaclWriter};
use crate::validator::processor::{DataValidation, ShaclProcessor};
use crate::validator::report::ValidationReport;
use crate::validator::{ShaclConfig, ShaclValidationMode};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use sparql_service::RdfData;

const PREFIXES: &str = "prefix sh: <http://www.w3.org/ns/shacl#>
prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>
prefix : <http://example.org/>
";

fn rdf(graph: &str) -> RdfData {
    RdfData::from_str(
        &format!("{PREFIXES}{graph}"),
        &RDFFormat::Turtle,
        None,
        &ReaderMode::Strict,
    )
    .unwrap()
}

fn compile(graph: &str) -> IRSchema {
    let schema = ShaclParser::new(rdf(graph)).parse().unwrap();
    IRSchema::try_from(schema).unwrap()
}

/// Validates `graph`, which holds the shapes and the data, in `mode`.
fn validate_in(graph: &str, mode: ShaclValidationMode) -> ValidationReport {
    let schema = compile(graph);
    let mut validator: DataValidation = rdf(graph).into();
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

const PERSON: &str = r#"
:Person a sh:ShapeClass ;
  sh:property [ sh:path :name ; sh:minCount 1 ] .
"#;

#[test]
fn a_shape_class_is_a_shape() {
    let schema = compile(":Person a sh:ShapeClass .");
    let person = Object::iri(IriS::new_unchecked("http://example.org/Person"));
    assert!(schema.get_idx(&person).is_some());
}

#[test]
fn a_shape_class_targets_its_instances() {
    let graph = format!(
        r#"{PERSON}
:alice a :Person .
:bob a :Person ; :name "Bob" .
:carol :name "Carol" .
:dave a :Other .
"#
    );
    assert_eq!(failing(&graph), vec!["http://example.org/alice"]);
}

#[test]
fn a_shape_class_targets_the_instances_of_its_subclasses() {
    let graph = format!(
        r#"{PERSON}
:Student rdfs:subClassOf :Person .
:erin a :Student .
"#
    );
    assert_eq!(failing(&graph), vec!["http://example.org/erin"]);
}

#[test]
fn a_shape_class_has_the_constraints_of_a_node_shape() {
    let graph = r#"
:Color a sh:ShapeClass ; sh:in ( :red :green ) .
:red a :Color .
:blue a :Color .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/blue"]);
}

#[test]
fn a_class_that_is_a_node_shape_still_targets_its_instances() {
    let graph = r#"
:Person a rdfs:Class, sh:NodeShape ;
  sh:property [ sh:path :name ; sh:minCount 1 ] .
:alice a :Person .
"#;
    assert_eq!(failing(graph), vec!["http://example.org/alice"]);
}

#[test]
fn a_shape_class_keeps_its_target_when_written_back() {
    let mut writer = ShaclWriter::<OxigraphInMemory>::new();
    writer.register(&compile(PERSON)).unwrap();
    let mut out = Vec::new();
    writer.serialize(&RDFFormat::NTriples, &mut out).unwrap();
    let written = String::from_utf8(out).unwrap();

    let graph = format!("{written}\n:alice a :Person .\n:bob a :Person ; :name \"Bob\" .\n");
    assert_eq!(failing(&graph), vec!["http://example.org/alice"]);
}

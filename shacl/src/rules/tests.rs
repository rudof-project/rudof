//! Tests of the execution of rules that the W3C test suite does not cover.

#![cfg(all(feature = "sparql", not(target_family = "wasm")))]

use crate::ir::IRSchema;
use crate::rdf::ShaclParser;
use crate::rules::engine::Execution;
use crate::rules::{RuleSelection, RulesError, infer, infer_with};
use oxrdf::{Graph, Literal, NamedNode, Triple};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_impl::ReaderMode;
use sparql_service::RdfData;

const PREFIXES: &str = "prefix sh: <http://www.w3.org/ns/shacl#>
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
    IRSchema::compile(&ShaclParser::new(rdf(graph)).parse().unwrap()).unwrap()
}

fn ex(local: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("http://example.org/{local}"))
}

fn graph(triples: &[(&str, &str, Literal)]) -> Graph {
    triples
        .iter()
        .map(|(s, p, o)| Triple::new(ex(s), ex(p), o.clone()))
        .collect()
}

/// A rule set that reads the default values of `:area`, from `sh:expectedPredicate`.
const EXPECTED_AREA: &str = r#"
:RectangleShape a sh:NodeShape ;
  sh:targetClass :Rectangle ;
  sh:property [ sh:path :area ; sh:defaultValue 1 ] ;
  sh:rule [
    a sh:TripleRule ;
    sh:expectedPredicate :area ;
    sh:predicate :hasArea ;
    sh:object [ <http://www.w3.org/ns/shacl-node-expr#pathValues> :area ] ;
  ] .
:a a :Rectangle .
:b a :Rectangle ; :area 20 .
"#;

#[test]
fn derived_triples_are_visible_but_not_inferred() {
    let schema = compile(EXPECTED_AREA);
    let inferred = infer(&schema, &rdf(EXPECTED_AREA)).unwrap().into_graph();
    let expected = graph(&[("a", "hasArea", Literal::from(1)), ("b", "hasArea", Literal::from(20))]);
    assert_eq!(inferred, expected);
}

#[test]
fn a_rule_evaluates_the_sparql_functions() {
    let shapes = r#"
:RectangleShape a sh:NodeShape ;
  sh:targetClass :Rectangle ;
  sh:rule [
    a sh:TripleRule ;
    sh:predicate :area ;
    sh:object [ <http://www.w3.org/ns/sparql#multiply> (
      [ <http://www.w3.org/ns/shacl-node-expr#pathValues> :width ]
      [ <http://www.w3.org/ns/shacl-node-expr#pathValues> :height ]
    ) ] ;
  ] .
:a a :Rectangle ; :width 4 ; :height 5 .
"#;
    let inferred = infer(&compile(shapes), &rdf(shapes)).unwrap().into_graph();
    assert_eq!(inferred, graph(&[("a", "area", Literal::from(20))]));
}

#[test]
fn a_condition_of_a_rule_evaluates_its_sparql_constraint() {
    let shapes = r#"
:RectangleShape a sh:NodeShape ;
  sh:targetClass :Rectangle ;
  sh:rule [
    a sh:TripleRule ;
    sh:condition :NoArea ;
    sh:predicate :complete ;
    sh:object 0 ;
  ] .
:NoArea a sh:NodeShape ;
  sh:sparql [ sh:select "SELECT $this WHERE { $this <http://example.org/area> ?area }" ] .
:a a :Rectangle ; :area 20 .
:b a :Rectangle .
"#;
    let inferred = infer(&compile(shapes), &rdf(shapes)).unwrap().into_graph();
    assert_eq!(inferred, graph(&[("b", "complete", Literal::from(0))]));
}

#[test]
fn derived_triples_need_an_expected_predicate() {
    let shapes = EXPECTED_AREA.replace("sh:expectedPredicate :area ;", "");
    let schema = compile(&shapes);
    let inferred = infer(&schema, &rdf(&shapes)).unwrap().into_graph();
    assert_eq!(inferred, graph(&[("b", "hasArea", Literal::from(20))]));
}

#[test]
fn derived_triples_that_rules_infer_are_kept() {
    let shapes = format!(
        "{EXPECTED_AREA}
:AreaRule a sh:TripleRule ; sh:subject :a ; sh:predicate :area ; sh:object 1 ."
    );
    let schema = compile(&shapes);
    let inferred = infer(&schema, &rdf(&shapes)).unwrap().into_graph();
    let expected = graph(&[
        ("a", "area", Literal::from(1)),
        ("a", "hasArea", Literal::from(1)),
        ("b", "hasArea", Literal::from(20)),
    ]);
    assert_eq!(inferred, expected);
}

const RULE_SETS: &str = r#"
:Rule1 a sh:TripleRule ; sh:subject :a ; sh:predicate :p ; sh:object 1 .
:Rule2 a sh:TripleRule ; sh:subject :a ; sh:predicate :q ; sh:object 2 .
:RuleSet1 a sh:RuleSet ; sh:hasRule :Rule1 ; sh:includesRuleSet :RuleSet2 .
:RuleSet2 a sh:RuleSet ; sh:hasRule :Rule2 .
"#;

fn select(rule_sets: &[&str]) -> RuleSelection {
    RuleSelection::RuleSets(rule_sets.iter().map(|r| Object::iri(IriS::new_unchecked(r))).collect())
}

#[test]
fn a_rule_set_runs_its_rules_and_those_it_includes() {
    let schema = compile(RULE_SETS);
    let data = rdf(RULE_SETS);
    let only2 = infer_with(&schema, &data, &select(&["http://example.org/RuleSet2"])).unwrap();
    assert_eq!(only2.into_graph(), graph(&[("a", "q", Literal::from(2))]));
    let both = infer_with(&schema, &data, &select(&["http://example.org/RuleSet1"])).unwrap();
    assert_eq!(
        both.into_graph(),
        graph(&[("a", "p", Literal::from(1)), ("a", "q", Literal::from(2))])
    );
}

#[test]
fn an_unknown_rule_set_is_a_failure() {
    let schema = compile(RULE_SETS);
    let result = infer_with(&schema, &rdf(RULE_SETS), &select(&["http://example.org/Missing"]));
    assert!(matches!(result, Err(RulesError::UnknownRuleSet(_))), "{result:?}");
}

#[test]
fn a_rule_that_never_stops_is_a_failure() {
    let shapes = r#"
:Counter a sh:SPARQLRule ;
  sh:construct "CONSTRUCT { [] <http://example.org/p> 1 } WHERE { }" ."#;
    let schema = compile(shapes);
    let rules: Vec<_> = schema.rules().rules.iter().collect();
    let result = Execution::new(&schema, Graph::new()).with_max_iterations(5).run(&rules);
    assert!(matches!(result, Err(RulesError::MaxIterations(5))), "{result:?}");
}

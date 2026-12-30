//! The paths `p*` and `p?` of a term that is not in the graph.

use crate::rdf_core::RDFFormat;
use crate::rdf_core::query::{QueryRDF, QueryResultFormat};
use crate::rdf_impl::{OxigraphInMemory, ReaderMode};
use oxrdf::NamedNode;

const DATA: &str = "PREFIX : <http://example.org/> :a :p :b . :b :p :a , :c . :x :label \"X\" .";

fn graph() -> OxigraphInMemory {
    let mut graph = OxigraphInMemory::from_str(DATA, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
    graph.ensure_store().unwrap();
    graph
}

/// The values of `?v` in order, and the number of solutions in the same query with a pre-bound
/// variable.
fn values(pattern: &str) -> String {
    let graph = graph();
    let query = format!("PREFIX : <http://example.org/> SELECT ?v {{ {pattern} }} ORDER BY ?v");
    let solutions = graph.query_select(&query).unwrap();
    let values: Vec<_> = solutions
        .iter()
        .map(|s| s.find_solution(0).unwrap().to_string())
        .collect();
    let this = NamedNode::new_unchecked("http://example.org/a").into();
    let prebound = graph
        .query_select_prebound(&query, &[("this", &this)])
        .unwrap()
        .unwrap();
    assert_eq!(prebound.iter().count(), values.len(), "{pattern}");
    values
        .join(" ")
        .replace("http://example.org/", ":")
        .replace(['<', '>', '"'], "")
}

#[test]
fn a_term_always_matches_itself() {
    for (pattern, expected) in [
        (":none :p* ?v", ":none"),
        ("?v :p* :none", ":none"),
        (":none :p? ?v", ":none"),
        ("?v :p* 'x'", "x"),
        // Only once
        (":a :p* ?v", ":a :b :c"),
        (":a :p? ?v", ":a :b"),
        ("?v :p* :c", ":a :b :c"),
        (":a :p+ ?v", ":a :b :c"),
        (":none :p+ ?v", ""),
        ("VALUES ?v { 'x' } :none :p* :none", "x"),
        ("VALUES ?v { 'x' } :none :p* :other", ""),
        // With other patterns
        ("?q :sub* :label . ?x ?q ?v", "X"),
        ("VALUES ?v { 'x' } FILTER EXISTS { :none :p* ?x }", "x"),
        ("OPTIONAL { :none :p* ?v }", ":none"),
        ("{ SELECT ?v { :none :p* ?v } }", ":none"),
    ] {
        assert_eq!(values(pattern), expected, "{pattern}");
    }
}

#[test]
fn all_the_types_of_query() {
    let graph = graph();
    let where_clause = "WHERE { <http://example.org/none> <http://example.org/p>* ?v }";
    assert!(graph.query_ask(&format!("ASK {where_clause}")).unwrap());
    let query = format!("CONSTRUCT {{ ?v a ?v }} {where_clause}");
    let triples = graph.query_construct(&query, &QueryResultFormat::Turtle).unwrap();
    assert!(triples.contains("<http://example.org/none>"), "{triples}");
}

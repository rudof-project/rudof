//! The pre-binding of variables, which follows the values insertion of SHACL-SPARQL. Each query
//! runs in the store, and as the text that an endpoint gets.

use crate::rdf_core::query::{QueryRDF, prebind_query};
use crate::rdf_core::{NeighsRDF, RDFFormat};
use crate::rdf_impl::{OxigraphInMemory, ReaderMode};
use oxrdf::{BlankNode, NamedNode, Term};

const DATA: &str = "PREFIX : <http://example.org/>
:a :p :v ; :label \"A\" . :b :p :v , :w . :c :q :v .
_:x :p :v ; :label \"X\" . _:y :q :v .";

fn graph() -> OxigraphInMemory {
    let mut graph = OxigraphInMemory::from_str(DATA, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
    graph.ensure_store().unwrap();
    graph
}

fn iri(name: &str) -> Term {
    NamedNode::new_unchecked(format!("http://example.org/{name}")).into()
}

/// The blank node with the label "X", and the other one.
fn blank_nodes(graph: &OxigraphInMemory) -> (Term, Term) {
    let find = |property: &str| -> Term {
        let property = NamedNode::new_unchecked(format!("http://example.org/{property}"));
        let mut triples = graph.triples_with_predicate(&property).unwrap();
        triples.find(|t| t.subject.is_blank_node()).unwrap().subject.into()
    };
    (find("p"), find("q"))
}

/// The number of solutions of `SELECT $this WHERE group`.
fn count(graph: &OxigraphInMemory, group: &str, this: &Term) -> usize {
    let query = format!("PREFIX : <http://example.org/> SELECT $this WHERE {group}");
    let solutions = graph.query_select_prebound(&query, &[("this", this)]).unwrap().unwrap();
    for solution in solutions.iter() {
        assert_eq!(solution.find_solution("this"), Some(this), "{query}");
    }
    let count = solutions.iter().count();
    if !this.is_blank_node() {
        let text = prebind_query(&query, &[("this", this.clone())]).unwrap();
        let solutions = graph
            .query_select(&text)
            .unwrap_or_else(|e| panic!("{query}\n{text}\n{e}"));
        assert_eq!(solutions.iter().count(), count, "{query}\n{text}");
    }
    count
}

/// The nodes with a solution are the ones with the property `:p`.
fn assert_selects_p(group: &str) {
    let graph = graph();
    let (x, y) = blank_nodes(&graph);
    for (node, expected) in [(iri("a"), true), (iri("c"), false), (x, true), (y, false)] {
        assert_eq!(count(&graph, group, &node) > 0, expected, "{group} {node}");
    }
}

/// `group` has one solution for each node.
fn assert_selects_all(group: &str) {
    let graph = graph();
    let (x, y) = blank_nodes(&graph);
    for node in [iri("a"), iri("c"), iri("absent"), x, y] {
        assert_eq!(count(&graph, group, &node), 1, "{group} {node}");
    }
}

#[test]
fn a_variable_has_its_value_in_each_group() {
    for group in [
        "{ FILTER (bound($this)) }",
        "{ { FILTER (bound($this)) } }",
        "{ { { FILTER (bound($this)) } FILTER (true) } FILTER (bound($this)) }",
        "{ { FILTER (false) } UNION { FILTER (bound($this)) } }",
        "{ { FILTER (1 = 2) } UNION { FILTER (bound($this)) } }",
        "{ OPTIONAL { FILTER (!bound($this)) BIND (1 AS ?no) } FILTER (!bound(?no)) }",
        "{ BIND ($this AS ?that) FILTER (sameTerm(?that, $this)) }",
        "{ VALUES ?v { 1 } FILTER (bound($this)) }",
        "{ FILTER EXISTS { FILTER (bound($this)) } }",
        "{ FILTER NOT EXISTS { FILTER EXISTS { FILTER (!bound($this)) } } }",
    ] {
        assert_selects_all(group);
    }
}

#[test]
fn a_variable_has_its_value_in_subqueries() {
    for group in [
        "{ { SELECT $this WHERE { FILTER (bound($this)) } } }",
        // The subquery does not project it
        "{ { SELECT ?that WHERE { BIND ($this AS ?that) } } FILTER (sameTerm(?that, $this)) }",
        "{ { SELECT (COUNT(*) AS ?n) WHERE { FILTER (bound($this)) } } FILTER (?n = 1 && bound($this)) }",
    ] {
        assert_selects_all(group);
    }
    for group in [
        "{ $this :p ?v }",
        "{ { SELECT ?v WHERE { $this :p ?v } } }",
        "{ { SELECT (COUNT(?v) AS ?n) WHERE { $this :p ?v } } FILTER (?n > 0) }",
        // The value restricts the solutions before LIMIT
        "{ { SELECT $this ?v WHERE { $this :p ?v } LIMIT 1 } }",
        "{ OPTIONAL { { SELECT $this ?v WHERE { $this :p ?v } LIMIT 1 } } FILTER (bound(?v)) }",
        "{ { SELECT $this (SAMPLE(?o) AS ?v) WHERE { $this :p ?o } GROUP BY $this HAVING (COUNT(?o) > 0) LIMIT 1 } }",
    ] {
        assert_selects_p(group);
    }
}

#[test]
fn a_variable_restricts_each_pattern() {
    for group in [
        "{ { $this :p ?v } UNION { FILTER (1 = 2) } }",
        "{ FILTER EXISTS { $this :p ?v } }",
        "{ ?s :p+ ?v FILTER (?s = $this) }",
        "{ $this :p/^:p ?other }",
        "{ $this (:p|:absent)* ?v FILTER (?v = :v) }",
        "{ { FILTER (bound($this)) } $this :p ?v . FILTER (bound($this)) }",
    ] {
        assert_selects_p(group);
    }
}

#[test]
fn a_variable_can_be_in_any_position() {
    let graph = graph();
    assert_eq!(count(&graph, "{ ?s $this ?o }", &iri("p")), 4);
    assert_eq!(count(&graph, "{ ?s ?p $this }", &iri("w")), 1);
    // A literal and a blank node have no solution as a predicate
    assert_eq!(count(&graph, "{ ?s $this ?o }", &BlankNode::default().into()), 0);
    let label: Term = oxrdf::Literal::from("A").into();
    assert_eq!(count(&graph, "{ $this ?p ?o }", &label), 0);
    assert_eq!(count(&graph, "{ ?s ?p $this }", &label), 1);
}

#[test]
fn a_query_can_have_many_variables() {
    let graph = graph();
    let query = "PREFIX : <http://example.org/>
SELECT ?s WHERE { { ?s $path $value } UNION { SELECT ?s WHERE { ?s ?p $value FILTER (?p = $path) } } }";
    let (x, _) = blank_nodes(&graph);
    let bindings = [("path", &iri("p")), ("value", &iri("v")), ("this", &x)];
    let solutions = graph.query_select_prebound(query, &bindings).unwrap().unwrap();
    assert_eq!(solutions.iter().count(), 6);
}

#[test]
fn the_text_of_a_query_has_no_blank_nodes() {
    let error = prebind_query("SELECT * { ?s ?p $this }", &[("this", BlankNode::default().into())]).unwrap_err();
    assert!(error.to_string().contains("blank node"), "{error}");
    let error = prebind_query("SELECT * {", &[]).unwrap_err();
    assert!(error.to_string().contains("parsing"), "{error}");
}

/// Some services of an endpoint do not accept other patterns inside.
#[test]
fn a_service_gets_only_the_variables_that_it_mentions() {
    let this = [("this", iri("a"))];
    let label = "SERVICE <http://example.org/labels> { ?param <http://example.org/language> \"en\" }";
    let text = prebind_query(&format!("SELECT * {{ $this ?p ?o {label} }}"), &this).unwrap();
    let service = &text[text.find("SERVICE").unwrap()..];
    assert!(!service.contains("VALUES"), "{text}");
    let text = prebind_query("SELECT * { SERVICE <http://example.org/> { $this ?p ?o } }", &this).unwrap();
    let service = &text[text.find("SERVICE").unwrap()..];
    assert!(service.contains("VALUES"), "{text}");
}

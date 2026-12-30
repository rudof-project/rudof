use crate::rdf_core::query::QueryRDF;
use crate::rdf_core::{NeighsRDF, RDFFormat};
use crate::rdf_impl::{OxigraphInMemory, QueryFunctions, ReaderMode, called_functions};
use oxrdf::{Literal, Term};

const DATA: &str = "PREFIX : <http://example.org/> :a :p 1 , 2 . _:b :p 3 .";

/// `:show(a, b)`, with `b` optional, is the text of its arguments and the size of the graph.
fn graph() -> OxigraphInMemory {
    let mut graph = OxigraphInMemory::from_str(DATA, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
    graph.ensure_store().unwrap();
    let show = |graph: &OxigraphInMemory, arguments: &[Option<Term>]| {
        let arguments: Vec<_> = arguments
            .iter()
            .map(|a| a.as_ref().map_or("-".to_owned(), ToString::to_string))
            .collect();
        let size = graph.triples().ok()?.count();
        Some(Literal::from(format!("{} {size}", arguments.join(" "))).into())
    };
    let functions = QueryFunctions::default()
        .with_function("http://example.org/show", vec![false, true], show)
        .with_function("http://example.org/error", vec![], |_, _| None)
        .with_function("http://www.w3.org/2001/XMLSchema#integer", vec![], |_, _| None);
    graph.set_query_functions(functions);
    graph
}

fn ask(condition: &str) -> bool {
    let query = format!("PREFIX : <http://example.org/> ASK {{ {condition} }}");
    graph().query_ask_prebound(&query, &[]).unwrap().unwrap()
}

#[test]
fn a_query_calls_the_functions_of_the_graph() {
    for condition in [
        "FILTER (:show('x') = '\"x\" 3')",
        "FILTER (:show('x', 'y') = '\"x\" \"y\" 3')",
        "BIND (:show('x') AS ?x) FILTER (bound(?x))",
        "FILTER EXISTS { :a :p ?v FILTER (contains(:show(?v), '2')) }",
        "FILTER (contains(:show(:show('x')), 'x'))",
        "{ SELECT (MAX(:show('x')) AS ?m) { } } FILTER (?m = '\"x\" 3')",
        "FILTER (xsd:integer('1') = 1)",
    ] {
        let condition = condition.replace("xsd:integer", "<http://www.w3.org/2001/XMLSchema#integer>");
        assert!(ask(&condition), "{condition}");
    }
}

#[test]
fn an_error_of_an_argument_is_an_error_unless_it_is_optional() {
    let blank_node = "?b :p 3 .";
    assert!(ask("FILTER (:show('x', 1/0) = '\"x\" - 3')"));
    assert!(ask("FILTER (:show('x', ?none) = '\"x\" - 3')"));
    for call in [
        ":show(1/0)",
        ":show(?none, 'y')",
        ":show(?b)",
        ":show('x', ?b)",
        ":show('x', 'y', ?b)",
        ":error()",
    ] {
        assert!(
            ask(&format!("{blank_node} BIND ({call} AS ?v) FILTER (!bound(?v))")),
            "{call}"
        );
    }
}

#[test]
fn the_calls_of_a_query() {
    let query = "PREFIX : <http://example.org/> PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
        SELECT ?s { ?s ?p ?o FILTER (:f(:g(?o)) && xsd:integer(?o) && strlen(?o)) SERVICE :s { BIND (:h() AS ?h) } }";
    let expected = ["http://example.org/f", "http://example.org/g"];
    assert!(called_functions(query).iter().eq(expected));
    assert!(called_functions("not a query").is_empty());
}

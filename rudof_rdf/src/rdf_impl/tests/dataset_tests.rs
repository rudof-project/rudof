//! RDF datasets in memory: a default graph and named graphs.

use crate::rdf_core::{BlankNodeMode, BuildRDF, NeighsRDF, RDFFormat};
use crate::rdf_impl::{OxigraphInMemory, ReaderMode};
use oxrdf::{NamedNode, NamedOrBlankNode};

const TRIG: &str = r#"
PREFIX : <http://example.org/>
:alice :name "Alice" .
:g1 { :bob :name "Bob" ; :knows :alice . }
GRAPH :g2 { :carol :name "Carol" ; :knows :bob . }
"#;

fn read(data: &str, format: RDFFormat) -> OxigraphInMemory {
    OxigraphInMemory::from_str(data, &format, None, &ReaderMode::Strict).unwrap()
}

fn iri(name: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("http://example.org/{name}"))
}

/// The quads in order, as N-Quads with `:` for the namespace.
fn quads(dataset: &OxigraphInMemory) -> Vec<String> {
    let mut quads: Vec<_> = dataset
        .quads()
        .map(|q| {
            q.to_string()
                .replace("http://example.org/", ":")
                .replace(['<', '>'], "")
        })
        .collect();
    quads.sort();
    quads
}

fn names(dataset: &OxigraphInMemory) -> Vec<String> {
    dataset.graph_names().iter().map(ToString::to_string).collect()
}

fn merged(documents: &[(Option<&str>, &str)]) -> OxigraphInMemory {
    let mut dataset = OxigraphInMemory::new();
    for (source, trig) in documents {
        dataset
            .merge_document(*source, |d| {
                d.merge_from_reader(
                    &mut trig.as_bytes(),
                    "test",
                    &RDFFormat::TriG,
                    Some("http://example.org/"),
                    &ReaderMode::Strict,
                )
            })
            .unwrap();
    }
    dataset
}

#[test]
fn trig_keeps_the_named_graphs() {
    let dataset = read(TRIG, RDFFormat::TriG);
    assert_eq!(
        quads(&dataset),
        [
            ":alice :name \"Alice\"",
            ":bob :knows :alice :g1",
            ":bob :name \"Bob\" :g1",
            ":carol :knows :bob :g2",
            ":carol :name \"Carol\" :g2",
        ]
    );
    assert_eq!(names(&dataset), ["<http://example.org/g1>", "<http://example.org/g2>"]);
    assert!(dataset.has_named_graphs());
}

#[test]
fn the_triples_are_the_ones_of_the_default_graph() {
    let dataset = read(TRIG, RDFFormat::TriG);
    assert_eq!(dataset.len(), 1);
    let triples: Vec<_> = dataset.triples().unwrap().collect();
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].subject, iri("alice").into());
}

#[test]
fn nquads_and_jsonld_keep_the_named_graphs() {
    let nquads = "<http://example.org/a> <http://example.org/p> <http://example.org/b> .\n\
                  <http://example.org/a> <http://example.org/p> <http://example.org/c> <http://example.org/g> .";
    let jsonld = r#"[
        {"@id": "http://example.org/a", "http://example.org/p": {"@id": "http://example.org/b"}},
        {"@id": "http://example.org/g", "@graph": [
            {"@id": "http://example.org/a", "http://example.org/p": {"@id": "http://example.org/c"}}]}
    ]"#;
    for (data, format) in [(nquads, RDFFormat::NQuads), (jsonld, RDFFormat::JsonLd)] {
        assert_eq!(quads(&read(data, format)), [":a :p :b", ":a :p :c :g"], "{format}");
    }
}

#[test]
fn a_graph_without_names_has_no_named_graphs() {
    let graph = read("PREFIX : <http://example.org/> :a :p :b .", RDFFormat::Turtle);
    assert!(!graph.has_named_graphs());
    assert!(graph.graph_names().is_empty());
}

#[test]
fn a_named_graph_is_a_graph() {
    let dataset = read(TRIG, RDFFormat::TriG);
    let graph = dataset.named_graph(&iri("g1").into()).unwrap();
    assert_eq!(quads(&graph), [":bob :knows :alice", ":bob :name \"Bob\""]);
    assert!(!graph.has_named_graphs());
    assert!(graph.prefixmap().find("").is_some(), "the prefixes are kept");
    assert!(dataset.named_graph(&iri("other").into()).is_none());
}

#[test]
fn a_triple_can_be_added_to_a_named_graph() {
    let mut dataset = read(TRIG, RDFFormat::TriG);
    dataset
        .add_triple_in_graph(iri("g3"), iri("dave"), iri("knows"), iri("carol"))
        .unwrap();
    assert_eq!(dataset.len(), 1);
    let graph = dataset.named_graph(&iri("g3").into()).unwrap();
    assert_eq!(quads(&graph), [":dave :knows :carol"]);
}

// Blank nodes

#[test]
fn the_graphs_of_a_document_share_the_blank_nodes() {
    let dataset = merged(&[
        (None, "<a> <p> _:b ."),
        (None, "_:b <p> 1 . <g> { _:b <p> 2 } _:b { <x> <p> 3 }"),
    ]);
    let nodes = |object: &str| {
        dataset
            .quads()
            .find(|q| q.object.to_string().starts_with(object))
            .unwrap()
            .clone()
    };
    let node = nodes("\"1\"").subject;
    assert_ne!(node.to_string(), "_:b", "the node of the first document is another one");
    assert_eq!(nodes("\"2\"").subject, node);
    assert_eq!(nodes("\"3\"").graph_name, node.into());
}

#[test]
fn a_label_in_a_named_graph_is_a_conflict_too() {
    let dataset = merged(&[(None, "<g> { <a> <p> _:b }"), (None, "<z> <p> _:b .")]);
    let objects: std::collections::HashSet<_> = dataset.quads().map(|q| q.object.to_string()).collect();
    assert_eq!(objects.len(), 2);
}

#[test]
fn a_dataset_that_is_read_again_does_not_change() {
    let (first, second) = ("<g> { <a> <p> _:b }", "_:b { <z> <p> _:b }");
    let once = merged(&[(Some("1"), first), (Some("2"), second)]);
    let twice = merged(&[
        (Some("1"), first),
        (Some("2"), second),
        (Some("1"), first),
        (Some("2"), second),
    ]);
    assert_eq!(once.quads().count(), 2);
    assert_eq!(twice.quads().count(), 2);
}

#[test]
fn blank_nodes_are_renamed_in_all_the_graphs() {
    let first = merged(&[(None, "_:b { _:b <p> _:b }")]);
    let second = merged(&[(None, "<a> <p> _:b .")]);
    let renames = first.blank_node_conflicts(&second);
    assert_eq!(renames.len(), 1);
    let renamed = first.with_renamed_blank_nodes(&renames);
    let quad = renamed.quads().next().unwrap();
    let new = renames.values().next().unwrap().clone();
    assert_eq!(quad.subject, NamedOrBlankNode::BlankNode(new.clone()));
    assert_eq!(quad.graph_name, new.into());
}

// Output

fn write(dataset: &OxigraphInMemory, format: RDFFormat, mode: BlankNodeMode) -> String {
    let mut out = Vec::new();
    dataset.serialize_with_blank_node_mode(&format, mode, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn the_formats_for_datasets_write_the_named_graphs() {
    let dataset = read(TRIG, RDFFormat::TriG);
    for format in [RDFFormat::TriG, RDFFormat::NQuads, RDFFormat::JsonLd] {
        let text = write(&dataset, format, BlankNodeMode::default());
        assert_eq!(quads(&read(&text, format)), quads(&dataset), "{format}:\n{text}");
    }
}

#[test]
fn the_formats_for_graphs_write_the_default_graph() {
    let dataset = read(TRIG, RDFFormat::TriG);
    for format in [RDFFormat::Turtle, RDFFormat::NTriples, RDFFormat::Rdfxml, RDFFormat::N3] {
        let text = write(&dataset, format, BlankNodeMode::default());
        assert_eq!(
            quads(&read(&text, format)),
            [":alice :name \"Alice\""],
            "{format}:\n{text}"
        );
    }
}

#[test]
fn simple_labels_are_the_same_in_all_the_graphs() {
    let dataset = merged(&[(None, "<a> <p> _:long1 . <g> { _:long1 <q> 1 } _:long1 { <x> <p> 3 }")]);
    let text = write(&dataset, RDFFormat::NQuads, BlankNodeMode::Simplify);
    assert_eq!(text.matches("_:b0").count(), 3, "{text}");
    assert!(!text.contains("long1"), "{text}");
}

// Queries

#[cfg(feature = "sparql")]
mod queries {
    use super::*;
    use crate::rdf_core::query::{QueryRDF, QueryResultFormat};

    fn dataset() -> OxigraphInMemory {
        let mut dataset = read(TRIG, RDFFormat::TriG);
        dataset.ensure_store().unwrap();
        dataset
    }

    /// The rows of a query, with the values separated by a space.
    fn rows(query: &str) -> Vec<String> {
        dataset()
            .query_select(&format!("PREFIX : <http://example.org/> {query}"))
            .unwrap()
            .iter()
            .map(|row| {
                (0..row.variables().len())
                    .map(|i| row.find_solution(i).map_or("-".to_owned(), ToString::to_string))
                    .collect::<Vec<_>>()
                    .join(" ")
                    .replace("http://example.org/", ":")
                    .replace(['<', '>', '"'], "")
            })
            .collect()
    }

    #[test]
    fn select_from_the_graphs_of_a_dataset() {
        for (query, expected) in [
            // Without GRAPH, the query uses only the default graph
            ("SELECT ?n { ?x :name ?n }", vec!["Alice"]),
            ("SELECT ?n { GRAPH :g1 { ?x :name ?n } }", vec!["Bob"]),
            ("SELECT ?n { GRAPH :none { ?x :name ?n } }", vec![]),
            (
                "SELECT ?g ?n { GRAPH ?g { ?x :name ?n } } ORDER BY ?g",
                vec![":g1 Bob", ":g2 Carol"],
            ),
            ("SELECT ?g { GRAPH ?g {} } ORDER BY ?g", vec![":g1", ":g2"]),
            // A named graph and the default graph
            ("SELECT ?n { GRAPH :g1 { ?x :knows ?y } ?y :name ?n }", vec!["Alice"]),
            // Two named graphs
            (
                "SELECT ?m ?n { GRAPH ?g { ?x :knows ?y ; :name ?m } GRAPH ?h { ?y :name ?n } }",
                vec!["Carol Bob"],
            ),
            // FROM replaces the default graph, and there are no named graphs
            ("SELECT ?n FROM :g1 { ?x :name ?n }", vec!["Bob"]),
            (
                "SELECT ?n FROM :g1 FROM :g2 { ?x :name ?n } ORDER BY ?n",
                vec!["Bob", "Carol"],
            ),
            ("SELECT ?n FROM :g1 { GRAPH ?g { ?x :name ?n } }", vec![]),
            // FROM NAMED selects the named graphs, and the default graph is empty
            (
                "SELECT ?g ?n FROM NAMED :g2 { GRAPH ?g { ?x :name ?n } }",
                vec![":g2 Carol"],
            ),
            ("SELECT ?n FROM NAMED :g2 { ?x :name ?n }", vec![]),
            (
                "SELECT ?n ?m FROM :g1 FROM NAMED :g2 { ?x :name ?n . GRAPH ?g { ?y :knows ?x ; :name ?m } }",
                vec!["Bob Carol"],
            ),
            // Paths stay in the graph
            (
                "SELECT ?y { GRAPH :g2 { :carol :knows* ?y } } ORDER BY ?y",
                vec![":bob", ":carol"],
            ),
            (
                "SELECT ?y FROM :g1 FROM :g2 { :carol :knows+ ?y } ORDER BY ?y",
                vec![":alice", ":bob"],
            ),
            (
                "SELECT ?n { ?x :name ?n FILTER NOT EXISTS { GRAPH ?g { ?y :knows ?x } } }",
                vec![],
            ),
        ] {
            assert_eq!(rows(query), expected, "{query}");
        }
    }

    #[test]
    fn a_blank_node_can_name_a_graph() {
        let mut dataset = merged(&[(None, "<a> <source> _:g . _:g { <b> <p> <c> }")]);
        dataset.ensure_store().unwrap();
        let query = "PREFIX : <http://example.org/> ASK { :a :source ?g GRAPH ?g { :b :p :c } }";
        assert!(dataset.query_ask(query).unwrap());
    }

    #[test]
    fn triple_terms_are_in_the_named_graphs() {
        let mut dataset = merged(&[(
            None,
            "PREFIX : <http://example.org/> :g { :alice :knows :bob {| :since 2020 |} }",
        )]);
        dataset.ensure_store().unwrap();
        let ask = |query: &str| {
            let query = format!("PREFIX : <http://example.org/> ASK {{ {query} }}");
            dataset.query_ask(&query).unwrap()
        };
        assert!(ask("GRAPH ?g { ?x :knows ?y {| :since 2020 |} }"));
        assert!(!ask("?x :knows ?y {| :since 2020 |}"));
    }

    #[test]
    fn ask_and_construct_use_the_named_graphs() {
        let dataset = dataset();
        let prefix = "PREFIX : <http://example.org/>";
        let ask = |query: &str| dataset.query_ask(&format!("{prefix} ASK {query}")).unwrap();
        assert!(ask("{ GRAPH :g1 { :bob :knows :alice } }"));
        assert!(!ask("{ :bob :knows :alice }"));
        assert!(ask("FROM :g1 { :bob :knows :alice }"));

        let turtle = dataset
            .query_construct(
                &format!("{prefix} CONSTRUCT {{ ?g :has ?x }} {{ GRAPH ?g {{ ?x :name ?n }} }}"),
                &QueryResultFormat::Turtle,
            )
            .unwrap();
        assert_eq!(
            quads(&read(&turtle, RDFFormat::Turtle)),
            [":g1 :has :bob", ":g2 :has :carol"]
        );
    }

    #[test]
    fn prebound_variables_reach_the_named_graphs() {
        let dataset = dataset();
        let (this, graph) = (iri("bob").into(), iri("g1").into());
        for (bindings, query) in [
            (vec![("this", &this)], "GRAPH :g1 { $this :name ?n }"),
            (vec![("this", &this)], "GRAPH ?g { $this :name ?n }"),
            (vec![("g", &graph)], "GRAPH ?g { ?x :name ?n }"),
        ] {
            let query = format!("PREFIX : <http://example.org/> SELECT ?n {{ {query} }}");
            let solutions = dataset.query_select_prebound(&query, &bindings).unwrap().unwrap();
            let values: Vec<_> = solutions
                .iter()
                .map(|s| s.find_solution(0).unwrap().to_string())
                .collect();
            assert_eq!(values, ["\"Bob\""], "{query}");
        }
    }

    #[test]
    fn a_change_in_a_named_graph_reaches_the_next_query() {
        let mut dataset = dataset();
        dataset
            .add_triple_in_graph(iri("g3"), iri("dave"), iri("knows"), iri("carol"))
            .unwrap();
        dataset.ensure_store().unwrap();
        let query = "PREFIX : <http://example.org/> ASK { GRAPH :g3 { :dave :knows :carol } }";
        assert!(dataset.query_ask(query).unwrap());
    }
}

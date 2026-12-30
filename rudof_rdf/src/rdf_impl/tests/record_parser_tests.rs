//! The properties that `RecordParser` reads are data, so a program can build it at run time.

use crate::rdf_core::parser::rdf_node_parser::constructors::{Field, RecordParser};
use crate::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use crate::rdf_core::{FocusRDF, RDFFormat};
use crate::rdf_impl::{OxigraphInMemory, ReaderMode};
use rudof_iri::IriS;

fn iri(local: &str) -> IriS {
    IriS::new_unchecked(&format!("http://example.org/{local}"))
}

fn graph() -> OxigraphInMemory {
    let text = r#"prefix : <http://example.org/>
        :full :lang "es" , "en" ; :min 1 ; :other 2 .
        :mandatory :lang "en" .
        :incomplete :min 1 ."#;
    OxigraphInMemory::from_str(text, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
}

/// The record of `node`, as text.
fn record(fields: Vec<Field>, node: &str) -> Option<Vec<(String, Vec<String>)>> {
    let record = RecordParser::new(fields).parse(&iri(node), &mut graph()).unwrap()?;
    let as_text = |(property, values): (IriS, Vec<oxrdf::Term>)| {
        let property = property.as_str().rsplit('/').next().unwrap().to_owned();
        (property, values.iter().map(ToString::to_string).collect())
    };
    Some(record.into_iter().map(as_text).collect())
}

fn lang_and_min() -> Vec<Field> {
    vec![Field::required(iri("lang")), Field::optional(iri("min"))]
}

#[test]
fn a_record_has_the_values_of_each_property_in_a_stable_order() {
    let langs = vec!["\"en\"".to_owned(), "\"es\"".to_owned()];
    let min = "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>".to_owned();
    assert_eq!(
        record(lang_and_min(), "full"),
        Some(vec![("lang".to_owned(), langs), ("min".to_owned(), vec![min])])
    );
}

#[test]
fn an_optional_property_without_values_is_not_in_the_record() {
    let lang = ("lang".to_owned(), vec!["\"en\"".to_owned()]);
    assert_eq!(record(lang_and_min(), "mandatory"), Some(vec![lang]));
}

#[test]
fn there_is_no_record_without_a_required_property() {
    assert_eq!(record(lang_and_min(), "incomplete"), None);
    assert_eq!(record(lang_and_min(), "unknown"), None);
}

#[test]
fn a_record_without_fields_is_empty() {
    assert_eq!(record(vec![], "full"), Some(vec![]));
}

#[test]
fn records_known_at_run_time_combine_with_other_parsers() {
    let kinds = [
        ("a", vec![Field::required(iri("lang"))]),
        ("b", vec![Field::required(iri("none"))]),
    ];
    let mut parsers: Vec<Box<dyn RDFNodeParse<OxigraphInMemory, Output = Vec<&str>>>> = Vec::new();
    for (name, fields) in kinds {
        parsers.push(Box::new(
            RecordParser::new(fields).map(move |record| record.map(|_| name).into_iter().collect()),
        ));
    }
    let first = RecordParser::new(vec![Field::required(iri("min"))]).map(|r| r.map(|_| "first").into_iter().collect());
    let mut graph = graph();
    graph.set_focus(&oxrdf::NamedNode::new_unchecked("http://example.org/full").into());
    assert_eq!(
        first.combine_many(parsers).parse_focused(&mut graph).unwrap(),
        vec!["first", "a"]
    );
}

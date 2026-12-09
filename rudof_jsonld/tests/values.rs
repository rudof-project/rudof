//! Cases that the HTML tests of the JSON-LD test suite do not cover.

use rudof_jsonld::JsonLdHtmlParser;
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

const BASE: &str = "http://example.org/doc";

fn assert_isomorphic(actual: &OxigraphInMemory, turtle: &str) {
    let expected = OxigraphInMemory::from_str(turtle, &RDFFormat::Turtle, Some(BASE), &ReaderMode::Strict).unwrap();
    let mut out = Vec::new();
    actual.serialize(&RDFFormat::NTriples, &mut out).unwrap();
    assert!(
        actual.is_isomorphic(&expected),
        "unexpected triples:\n{}",
        String::from_utf8(out).unwrap()
    );
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_script_type_can_have_parameters() {
        let html = r##"<script type="application/ld+json; charset=utf-8">
          {"@id": "#a", "http://example.org/name": "A"}</script>"##;
        let graph = JsonLdHtmlParser::new(BASE).unwrap().parse(html).unwrap();
        assert_isomorphic(&graph, r#"<#a> <http://example.org/name> "A" ."#);
    }

    #[test]
    fn parse_into_keeps_the_blank_nodes_of_each_document_apart() {
        let parser = JsonLdHtmlParser::new(BASE).unwrap();
        let mut graph = OxigraphInMemory::empty();
        for name in ["A", "B"] {
            let html = format!(
                r#"<script type="application/ld+json">{{"@id": "_:x", "http://example.org/name": "{name}"}}</script>"#
            );
            parser.parse_into(&html, &mut graph).unwrap();
        }
        assert_isomorphic(
            &graph,
            r#"_:a <http://example.org/name> "A" . _:b <http://example.org/name> "B" ."#,
        );
    }

}

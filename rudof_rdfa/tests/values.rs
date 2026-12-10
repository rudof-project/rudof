//! Cases that the RDFa test suite for HTML5 does not cover.

use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use rudof_rdfa::RdfaParser;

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
    fn literals_take_the_nearest_language() {
        let html = r##"<html lang="en"><body vocab="http://schema.org/">
          <p about="#a"><span property="name">Hello</span> <span property="name" lang="es">Hola</span>
          <span property="name" lang="">Hi</span></p></body></html>"##;
        let graph = RdfaParser::new(BASE).unwrap().parse(html).unwrap();
        assert_isomorphic(
            &graph,
            r#"@prefix schema: <http://schema.org/> .
               <> <http://www.w3.org/ns/rdfa#usesVocabulary> schema: .
               <#a> schema:name "Hello"@en, "Hola"@es, "Hi" ."#,
        );
    }

    #[test]
    fn an_html_literal_keeps_the_markup() {
        let html = r##"<p about="#a" property="http://example.org/p" datatype="rdf:HTML">E = mc<sup>2</sup></p>"##;
        let graph = RdfaParser::new(BASE).unwrap().parse(html).unwrap();
        assert_isomorphic(
            &graph,
            r#"<#a> <http://example.org/p> "E = mc<sup>2</sup>"^^<http://www.w3.org/1999/02/22-rdf-syntax-ns#HTML> ."#,
        );
    }

    #[test]
    fn parse_into_keeps_the_blank_nodes_of_each_document_apart() {
        let parser = RdfaParser::new(BASE).unwrap();
        let mut graph = OxigraphInMemory::empty();
        for name in ["A", "B"] {
            let html = format!(r#"<p about="_:x" property="http://example.org/name">{name}</p>"#);
            parser.parse_into(&html, &mut graph).unwrap();
        }
        assert_isomorphic(
            &graph,
            r#"_:a <http://example.org/name> "A" . _:b <http://example.org/name> "B" ."#,
        );
    }
}

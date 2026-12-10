//! Property value cases that the W3C suite does not cover.

use rudof_microdata::MicrodataParser;
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

const BASE: &str = "http://example.org/doc";

fn assert_converts_to(html: &str, turtle: &str) {
    let actual = MicrodataParser::new(BASE).unwrap().parse(html).unwrap();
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
        let html = r#"<html lang="en"><body>
          <div itemscope itemtype="http://schema.org/Thing">
            <span itemprop="name">Hello</span>
            <span itemprop="name" lang="es">Hola</span>
            <meta itemprop="name" xml:lang="fr" content="Bonjour">
            <span itemprop="name" lang="">Hi</span>
          </div></body></html>"#;
        assert_converts_to(
            html,
            r#"@prefix schema: <http://schema.org/> .
               [] a schema:Thing ; schema:name "Hello"@en, "Hola"@es, "Bonjour"@fr, "Hi" ."#,
        );
    }

    #[test]
    fn an_invalid_language_gives_a_simple_literal() {
        let html = r#"<div itemscope itemtype="http://schema.org/Thing" lang="not a tag">
          <span itemprop="name">Hello</span></div>"#;
        assert_converts_to(
            html,
            r#"@prefix schema: <http://schema.org/> .
               [] a schema:Thing ; schema:name "Hello" ."#,
        );
    }

    #[test]
    fn parse_into_adds_to_an_existing_graph() {
        let parser = MicrodataParser::new(BASE).unwrap();
        let mut graph = OxigraphInMemory::empty();
        parser
            .parse_into(
                r##"<p itemscope itemid="#a"><span itemprop="http://schema.org/name">A</span></p>"##,
                &mut graph,
            )
            .unwrap();
        parser
            .parse_into(
                r##"<p itemscope itemid="#b"><span itemprop="http://schema.org/name">B</span></p>"##,
                &mut graph,
            )
            .unwrap();
        assert_eq!(graph.len(), 2);
    }
}

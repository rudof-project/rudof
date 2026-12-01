//! Property value cases that the W3C suite does not cover.

use oxrdf::{Literal, Term};
use rudof_microdata::MicrodataParser;

fn objects(html: &str) -> Vec<Term> {
    MicrodataParser::new("http://example.org/doc")
        .unwrap()
        .parse(html)
        .unwrap()
        .into_iter()
        .filter(|t| t.predicate.as_str() == "http://schema.org/name")
        .map(|t| t.object)
        .collect()
}

#[test]
fn literals_take_the_nearest_language() {
    let html = r#"<html lang="en"><body>
      <div itemscope itemtype="http://schema.org/Thing">
        <span itemprop="name">Hello</span>
        <span itemprop="name" lang="es">Hola</span>
        <meta itemprop="name" xml:lang="fr" content="Bonjour">
        <span itemprop="name" lang="">Hi</span>
      </div></body></html>"#;
    assert_eq!(
        objects(html),
        vec![
            Literal::new_language_tagged_literal("Hello", "en").unwrap().into(),
            Literal::new_language_tagged_literal("Hola", "es").unwrap().into(),
            Literal::new_language_tagged_literal("Bonjour", "fr").unwrap().into(),
            Literal::new_simple_literal("Hi").into(),
        ]
    );
}

#[test]
fn an_invalid_language_gives_a_simple_literal() {
    let html = r#"<div itemscope itemtype="http://schema.org/Thing" lang="not a tag">
      <span itemprop="name">Hello</span></div>"#;
    assert_eq!(objects(html), vec![Literal::new_simple_literal("Hello").into()]);
}

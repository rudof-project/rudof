//! The extraction of RDF from HTML data: microdata, RDFa, or both (the default).

#[cfg(target_family = "wasm")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use rudof_lib::{
    Rudof, RudofConfig,
    formats::{DataFormat, HtmlExtraction, InputSpec, ResultDataFormat},
};
use std::str::FromStr;

const BASE: &str = "http://example.org/people";

/// Alice is in microdata, and Bob is in RDFa. Both are about the same vocabulary.
const MIXED_HTML: &str = r##"<!DOCTYPE html>
<html><body>
  <div itemscope itemid="#alice" itemtype="http://schema.org/Person">
    <span itemprop="name">Alice</span>
  </div>
  <div resource="#bob" typeof="http://schema.org/Person">
    <span property="http://schema.org/name">Bob</span>
  </div>
</body></html>"##;

const ALICE: &str = r#"<http://example.org/people#alice> <http://schema.org/name> "Alice" ."#;
const BOB: &str = r#"<http://example.org/people#bob> <http://schema.org/name> "Bob" ."#;

fn rudof_with_config(toml: &str) -> Rudof {
    let config = RudofConfig::from_str(&format!("base_iri = \"{BASE}\"\n{toml}")).unwrap();
    Rudof::new(config)
}

fn load(rudof: &mut Rudof, extraction: Option<&HtmlExtraction>) -> String {
    let data = [InputSpec::str(MIXED_HTML)];
    let mut builder = rudof.load_data().with_data(&data).with_data_format(&DataFormat::Html);
    if let Some(extraction) = extraction {
        builder = builder.with_html_extraction(extraction);
    }
    builder.execute().unwrap();
    let mut output = Vec::new();
    rudof
        .serialize_data(&mut output)
        .with_result_data_format(&ResultDataFormat::NTriples)
        .execute()
        .unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn html_extraction_names() {
    for (name, extraction) in [
        ("microdata", HtmlExtraction::Microdata),
        ("rdfa", HtmlExtraction::Rdfa),
        ("both", HtmlExtraction::Both),
    ] {
        assert_eq!(HtmlExtraction::from_str(name).unwrap(), extraction);
        assert_eq!(extraction.to_string(), name);
    }
    assert_eq!(HtmlExtraction::default(), HtmlExtraction::Both);
}

#[test]
fn both_is_the_default_and_merges_the_two_extractions() {
    let ntriples = load(&mut rudof_with_config(""), None);
    assert!(ntriples.contains(ALICE), "{ntriples}");
    assert!(ntriples.contains(BOB), "{ntriples}");
    assert_eq!(ntriples.lines().count(), 4, "{ntriples}");
}

#[test]
fn microdata_only() {
    let ntriples = load(&mut rudof_with_config(""), Some(&HtmlExtraction::Microdata));
    assert!(ntriples.contains(ALICE) && !ntriples.contains(BOB), "{ntriples}");
}

#[test]
fn rdfa_only() {
    let ntriples = load(&mut rudof_with_config(""), Some(&HtmlExtraction::Rdfa));
    assert!(!ntriples.contains(ALICE) && ntriples.contains(BOB), "{ntriples}");
}

#[test]
fn the_configuration_sets_the_default() {
    let mut rudof = rudof_with_config("[rdf]\nhtml_extraction = \"rdfa\"");
    let ntriples = load(&mut rudof, None);
    assert!(!ntriples.contains(ALICE) && ntriples.contains(BOB), "{ntriples}");
}

#[test]
fn the_builder_overrides_the_configuration_for_one_load() {
    let mut rudof = rudof_with_config("[rdf]\nhtml_extraction = \"rdfa\"");
    let ntriples = load(&mut rudof, Some(&HtmlExtraction::Microdata));
    assert!(ntriples.contains(ALICE) && !ntriples.contains(BOB), "{ntriples}");
    // The next load without an override uses the configuration again.
    rudof.reset_data().execute();
    let ntriples = load(&mut rudof, None);
    assert!(!ntriples.contains(ALICE) && ntriples.contains(BOB), "{ntriples}");
}

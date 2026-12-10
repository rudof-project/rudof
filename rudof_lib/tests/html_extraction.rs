//! The extraction of RDF from HTML data: microdata, RDFa, JSON-LD, or any of them (the default).

#[cfg(test)]
mod tests {
    #[cfg(target_family = "wasm")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use rudof_lib::{
        Rudof, RudofConfig,
        formats::{DataFormat, HtmlExtraction, InputSpec, ResultDataFormat},
    };
    use std::str::FromStr;

    const BASE: &str = "http://example.org/people";

    /// Alice is in microdata, Bob is in RDFa and Carol is in JSON-LD.
    const MIXED_HTML: &str = r##"<!DOCTYPE html>
<html><head>
  <script type="application/ld+json">
    {"@id": "#carol", "@type": "http://schema.org/Person", "http://schema.org/name": "Carol"}
  </script>
</head><body>
  <div itemscope itemid="#alice" itemtype="http://schema.org/Person">
    <span itemprop="name">Alice</span>
  </div>
  <div resource="#bob" typeof="http://schema.org/Person">
    <span property="http://schema.org/name">Bob</span>
  </div>
</body></html>"##;

    const ALICE: &str = r#"<http://example.org/people#alice> <http://schema.org/name> "Alice" ."#;
    const BOB: &str = r#"<http://example.org/people#bob> <http://schema.org/name> "Bob" ."#;
    const CAROL: &str = r#"<http://example.org/people#carol> <http://schema.org/name> "Carol" ."#;

    /// Which of Alice, Bob and Carol are in the N-Triples.
    fn people(ntriples: &str) -> [bool; 3] {
        [ALICE, BOB, CAROL].map(|triple| ntriples.contains(triple))
    }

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
            ("jsonld", HtmlExtraction::JsonLd),
            ("any", HtmlExtraction::Any),
        ] {
            assert_eq!(HtmlExtraction::from_str(name).unwrap(), extraction);
            assert_eq!(extraction.to_string(), name);
        }
        assert_eq!(HtmlExtraction::default(), HtmlExtraction::Any);
    }

    #[test]
    fn any_is_the_default_and_merges_the_three_extractions() {
        let ntriples = load(&mut rudof_with_config(""), None);
        assert_eq!(people(&ntriples), [true, true, true], "{ntriples}");
        assert_eq!(ntriples.lines().count(), 6, "{ntriples}");
        let ntriples = load(&mut rudof_with_config(""), Some(&HtmlExtraction::Any));
        assert_eq!(people(&ntriples), [true, true, true], "{ntriples}");
    }

    #[test]
    fn microdata_only() {
        let ntriples = load(&mut rudof_with_config(""), Some(&HtmlExtraction::Microdata));
        assert_eq!(people(&ntriples), [true, false, false], "{ntriples}");
    }

    #[test]
    fn rdfa_only() {
        let ntriples = load(&mut rudof_with_config(""), Some(&HtmlExtraction::Rdfa));
        assert_eq!(people(&ntriples), [false, true, false], "{ntriples}");
    }

    #[test]
    fn jsonld_only() {
        let ntriples = load(&mut rudof_with_config(""), Some(&HtmlExtraction::JsonLd));
        assert_eq!(people(&ntriples), [false, false, true], "{ntriples}");
    }

    #[test]
    fn the_configuration_sets_the_default() {
        let mut rudof = rudof_with_config("[rdf]\nhtml_extraction = \"jsonld\"");
        let ntriples = load(&mut rudof, None);
        assert_eq!(people(&ntriples), [false, false, true], "{ntriples}");
    }

    #[test]
    fn the_builder_overrides_the_configuration_for_one_load() {
        let mut rudof = rudof_with_config("[rdf]\nhtml_extraction = \"rdfa\"");
        let ntriples = load(&mut rudof, Some(&HtmlExtraction::Microdata));
        assert_eq!(people(&ntriples), [true, false, false], "{ntriples}");
        // The next load without an override uses the configuration again.
        rudof.reset_data().execute();
        let ntriples = load(&mut rudof, None);
        assert_eq!(people(&ntriples), [false, true, false], "{ntriples}");
    }
}

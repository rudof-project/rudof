//! HTML data: rudof extracts the RDF of the microdata in an HTML document and
//! then works with it as with any other RDF data.

#[cfg(test)]
mod test {
    #[cfg(target_family = "wasm")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use rudof_lib::{
        Rudof, RudofConfig,
        formats::{DataFormat, InputSpec, ResultDataFormat, ShaclValidationMode},
        types::{GraphRelation, QueryResult},
    };
    use shex_ast::shapemap::ValidationStatus;
    use std::str::FromStr;

    const BASE: &str = "http://example.org/people";

    const HTML: &str = r##"<!DOCTYPE html>
<html lang="en"><body>
  <div itemscope itemid="#alice" itemtype="http://schema.org/Person">
    <span itemprop="name">Alice</span>
    <data itemprop="age" value="23">twenty-three</data>
  </div>
  <div itemscope itemid="#bob" itemtype="http://schema.org/Person">
    <span itemprop="name">Bob</span>
    <span itemprop="age">unknown</span>
  </div>
</body></html>"##;

    const SHEX_SCHEMA: &str = r#"
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
prefix schema: <http://schema.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
<Person> { schema:name rdf:langString ; schema:age xsd:integer }
"#;

    const SHACL_SHAPES: &str = r#"
prefix schema: <http://schema.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
<PersonShape> a sh:NodeShape ;
  sh:targetClass schema:Person ;
  sh:property [ sh:path schema:age ; sh:datatype xsd:integer ] .
"#;

    fn rudof_with_base() -> Rudof {
        let config = RudofConfig::from_str(&format!("base_iri = \"{BASE}\"")).unwrap();
        Rudof::new(config)
    }

    fn rudof_with_html() -> Rudof {
        let mut rudof = rudof_with_base();
        rudof
            .load_data()
            .with_data(&[InputSpec::str(HTML)])
            .with_data_format(&DataFormat::Html)
            .execute()
            .unwrap();
        rudof
    }

    fn serialize(rudof: &mut Rudof) -> String {
        let mut output = Vec::new();
        rudof
            .serialize_data(&mut output)
            .with_result_data_format(&ResultDataFormat::NTriples)
            .execute()
            .unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn html_is_a_data_format() {
        assert_eq!(DataFormat::from_str("html").unwrap(), DataFormat::Html);
        assert_eq!(DataFormat::Html.to_string(), "html");
        assert_eq!(
            DataFormat::from_mime_type("text/html; charset=utf-8"),
            Some(DataFormat::Html)
        );
    }

    #[test]
    fn load_html_extracts_the_microdata() {
        let mut rudof = rudof_with_html();
        let ntriples = serialize(&mut rudof);
        assert!(ntriples.contains(r#"<http://example.org/people#alice> <http://schema.org/name> "Alice"@en ."#));
        assert!(ntriples.contains(
            r#"<http://example.org/people#alice> <http://schema.org/age> "23"^^<http://www.w3.org/2001/XMLSchema#integer> ."#
        ));
        assert_eq!(ntriples.lines().count(), 6);
    }

    #[test]
    fn html_merges_with_turtle() {
        let mut rudof = rudof_with_html();
        rudof
            .load_data()
            .with_data(&[InputSpec::str(
                "<http://example.org/people#alice> <http://schema.org/knows> <http://example.org/people#bob> .",
            )])
            .execute()
            .unwrap();
        assert_eq!(serialize(&mut rudof).lines().count(), 7);
    }

    #[test]
    fn shex_validation_of_html() {
        let mut rudof = rudof_with_html();
        rudof.load_shex_schema(&InputSpec::str(SHEX_SCHEMA)).execute().unwrap();
        rudof
            .load_shapemap(&InputSpec::str("<#alice>@<Person>, <#bob>@<Person>"))
            .execute()
            .unwrap();
        rudof.validate_shex().execute().unwrap();
        let status = |node: &str| -> ValidationStatus {
            rudof
                .shex_validation_results()
                .unwrap()
                .iter()
                .find(|(n, _, _)| n.to_string() == node)
                .unwrap_or_else(|| panic!("no ShEx result for {node}"))
                .2
                .clone()
        };
        assert!(status("http://example.org/people#alice").is_conformant());
        assert!(status("http://example.org/people#bob").is_non_conformant());
    }

    #[test]
    fn shacl_validation_of_html() {
        let mut rudof = rudof_with_html();
        rudof
            .load_shacl_shapes()
            .with_shacl_schema(&InputSpec::str(SHACL_SHAPES))
            .execute()
            .unwrap();
        rudof
            .validate_shacl()
            .with_shacl_validation_mode(&ShaclValidationMode::Native)
            .execute()
            .unwrap();
        let report = rudof.shacl_validation_results().unwrap();
        assert!(!report.conforms());
        // Bob's age is the plain string "unknown", not an integer.
        let focus_nodes: Vec<String> = report.results().iter().map(|r| r.focus_node().to_string()).collect();
        assert_eq!(focus_nodes, ["http://example.org/people#bob"]);
    }

    #[test]
    fn sparql_query_on_html() {
        let mut rudof = rudof_with_html();
        rudof
            .load_sparql_query(&InputSpec::str(
                "PREFIX schema: <http://schema.org/> SELECT ?name WHERE { ?p a schema:Person ; schema:name ?name }",
            ))
            .execute()
            .unwrap();
        rudof.run_query().execute().unwrap();
        let Some(QueryResult::Select(solutions)) = rudof.query_results() else {
            panic!("a SELECT query should leave SELECT solutions behind");
        };
        assert_eq!(solutions.iter().count(), 2);
    }

    #[test]
    fn compare_html_with_turtle() {
        let rudof = rudof_with_base();
        let html = InputSpec::str(
            r#"<p itemscope itemid="http://example.org/a"><span itemprop="http://example.org/name">A</span></p>"#,
        );
        let turtle = InputSpec::str(r#"<http://example.org/a> <http://example.org/name> "A" ."#);
        let relation = rudof
            .compare_data(&html, &turtle)
            .with_format1(&DataFormat::Html)
            .with_format2(&DataFormat::Turtle)
            .execute()
            .unwrap();
        assert_eq!(relation, GraphRelation::Isomorphic);
    }

    #[test]
    fn a_recursive_item_is_a_data_error() {
        let mut rudof = rudof_with_base();
        // The inner item refers to the element that holds its own parent item.
        let html = r#"<div itemscope><div id="ref">
            <div itemprop="friend" itemscope><div itemprop="friend" itemscope itemref="ref"></div></div>
        </div></div>"#;
        let error = rudof
            .load_data()
            .with_data(&[InputSpec::str(html)])
            .with_data_format(&DataFormat::Html)
            .execute()
            .unwrap_err();
        assert!(error.to_string().contains("recursion"), "{error}");
    }
}

use crate::{
    Rudof, RudofConfig,
    api::pgschema::implementations::load_pgschema::load_pgschema,
    api::pgschema::implementations::serialize_pgschema::serialize_pgschema,
    formats::{InputSpec, PgSchemaFormat},
};
use rudof_viz::VizEngine;
use std::str::FromStr;

const SCHEMA: &str = r#"
CREATE NODE TYPE ( PersonType : Person { name: STRING, OPTIONAL age: INTEGER CHECK > 18 }) ;
CREATE NODE TYPE ( StudentType : @PersonType & Student { id: INTEGER }) ;
CREATE EDGE TYPE (:@PersonType) -[KnowsType : knows { since: INTEGER }]-> (:@PersonType)
"#;

fn draw(format: PgSchemaFormat, viz_engine: Option<VizEngine>) -> String {
    let mut rudof = Rudof::new(RudofConfig::default());
    load_pgschema(&mut rudof, &InputSpec::str(SCHEMA), None).unwrap();
    let mut buffer = Vec::new();
    serialize_pgschema(&rudof, Some(&format), viz_engine.as_ref(), &mut buffer).unwrap();
    String::from_utf8(buffer).unwrap()
}

#[test]
fn plantuml_draws_the_types_as_class_boxes() {
    let text = draw(PgSchemaFormat::PlantUML, None);
    assert!(text.starts_with("@startuml"), "{text}");
    assert!(text.contains(r#"class "PersonType : Person""#), "{text}");
    assert!(text.contains("OPTIONAL age: INTEGER CHECK > 18"), "{text}");
    assert!(text.contains(r#"class "KnowsType : knows""#), "{text}");
    assert!(text.contains(" -|> "), "{text}");
}

#[test]
fn html_draws_an_interactive_page_with_d3_by_default() {
    let text = draw(PgSchemaFormat::Html, None);
    assert!(text.starts_with("<!DOCTYPE html>"), "{text}");
    assert!(text.contains("/d3@"), "{text}");
    assert!(text.contains("StudentType : Student"), "{text}");
}

#[test]
fn html_uses_the_given_engine() {
    let text = draw(PgSchemaFormat::Html, Some(VizEngine::Cytoscape));
    assert!(text.contains("/cytoscape@"), "{text}");
}

#[test]
fn the_visual_formats_can_be_written_but_not_read() {
    assert_eq!(PgSchemaFormat::from_str("svg").unwrap(), PgSchemaFormat::Svg);
    let mut rudof = Rudof::new(RudofConfig::default());
    let err = load_pgschema(&mut rudof, &InputSpec::str(SCHEMA), Some(&PgSchemaFormat::Svg)).unwrap_err();
    assert!(err.to_string().contains("can only be written"), "{err}");
}

#[test]
fn the_pg_visualization_section_configures_the_diagram() {
    let config = RudofConfig::from_str("[pg.visualization]\nshow_ids = false\n").unwrap();
    let mut rudof = Rudof::new(config);
    load_pgschema(&mut rudof, &InputSpec::str(SCHEMA), None).unwrap();
    let mut buffer = Vec::new();
    serialize_pgschema(&rudof, Some(&PgSchemaFormat::PlantUML), None, &mut buffer).unwrap();
    let text = String::from_utf8(buffer).unwrap();
    assert!(text.contains(r#"class "Person""#), "{text}");
}

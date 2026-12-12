use crate::{
    Rudof, RudofConfig,
    api::shacl::implementations::load_shacl_schema::load_shacl_schema,
    api::shacl::implementations::serialize_shacl_schema::serialize_shacl_schema,
    formats::{InputSpec, ShaclFormat},
};
use rudof_viz::VizEngine;
use std::str::FromStr;

const SHAPES: &str = r#"
prefix :    <http://example.org/>
prefix sh:  <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:Researcher a sh:NodeShape ;
  sh:targetClass :Human ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] ;
  sh:property [ sh:path :employer ; sh:node :Organization ] .
:Organization a sh:NodeShape .
"#;

fn draw(format: ShaclFormat, viz_engine: Option<VizEngine>, config: RudofConfig) -> String {
    let mut rudof = Rudof::new(config);
    load_shacl_schema(&mut rudof, Some(&InputSpec::str(SHAPES)), None, None, None).unwrap();
    let mut buffer = Vec::new();
    serialize_shacl_schema(&rudof, Some(&format), viz_engine.as_ref(), &mut buffer).unwrap();
    String::from_utf8(buffer).unwrap()
}

#[test]
fn plantuml_draws_the_shapes_as_class_boxes() {
    let text = draw(ShaclFormat::PlantUML, None, RudofConfig::default());
    assert!(text.starts_with("@startuml"), "{text}");
    assert!(text.contains(r#"class ":Researcher""#), "{text}");
    assert!(text.contains("targetClass=:Human"), "{text}");
    assert!(text.contains(":name : xsd:string"), "{text}");
    assert!(text.contains(r#"class ":Organization""#), "{text}");
    assert!(text.contains(" : :employer"), "{text}");
}

#[test]
fn html_draws_an_interactive_page_with_d3_by_default() {
    let text = draw(ShaclFormat::Html, None, RudofConfig::default());
    assert!(text.starts_with("<!DOCTYPE html>"), "{text}");
    assert!(text.contains("/d3@"), "{text}");
    assert!(text.contains(":Researcher"), "{text}");
}

#[test]
fn html_uses_the_given_engine() {
    let text = draw(ShaclFormat::Html, Some(VizEngine::Cytoscape), RudofConfig::default());
    assert!(text.contains("/cytoscape@"), "{text}");
}

#[test]
fn the_visual_formats_can_be_written_but_not_read() {
    assert_eq!(ShaclFormat::from_str("svg").unwrap(), ShaclFormat::Svg);
    let mut rudof = Rudof::new(RudofConfig::default());
    let err = load_shacl_schema(
        &mut rudof,
        Some(&InputSpec::str(SHAPES)),
        Some(&ShaclFormat::Svg),
        None,
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("can only be written"), "{err}");
}

#[test]
fn the_shacl_visualization_section_configures_the_diagram() {
    let config = RudofConfig::from_str("[shacl.visualization.shape_style]\nbackground_color = \"yellow\"\n").unwrap();
    let text = draw(ShaclFormat::PlantUML, None, config);
    assert!(text.contains("BackGroundColor Yellow"), "{text}");
}

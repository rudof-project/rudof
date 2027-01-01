use crate::{
    Rudof, RudofConfig,
    api::data::implementations::load_data::load_data,
    api::data::implementations::serialize_data::serialize_data,
    formats::{DataFormat, InputSpec, ResultDataFormat},
};
use rudof_rdf::rdf_impl::EndpointStrategy;
use std::str::FromStr;

const GRAPH: &str = r#"
(n1 {Person} [ name: "Tim Berners-Lee", birthDate: 1955 ])
(n2 {City, Metropolis} [ name: "London" ])
(n1) - (r1 {birthPlace}) -> (n2)
"#;

fn visualize(config: RudofConfig, format: ResultDataFormat) -> String {
    let mut rudof = Rudof::new(config);
    load_data(
        &mut rudof,
        Some(&[InputSpec::str(GRAPH)]),
        Some(&DataFormat::Pg),
        None,
        None,
        None,
        Some(false),
        None,
        EndpointStrategy::default(),
    )
    .unwrap();
    let mut buffer = Vec::new();
    serialize_data(&mut rudof, Some(&format), None, None, &mut buffer).unwrap();
    String::from_utf8(buffer).unwrap()
}

#[test]
fn plantuml_draws_nodes_and_edges_as_class_boxes() {
    let text = visualize(RudofConfig::default(), ResultDataFormat::PlantUML);
    assert!(text.starts_with("@startuml"), "{text}");
    assert!(text.contains(r#"class "n2 : City, Metropolis""#), "{text}");
    assert!(text.contains(r#"class "r1 : birthPlace""#), "{text}");
    assert!(text.contains("name: London"), "{text}");
}

#[test]
fn html_draws_an_interactive_page() {
    let text = visualize(RudofConfig::default(), ResultDataFormat::Html);
    assert!(text.contains("<html"), "{text}");
    assert!(text.contains("n2 : City, Metropolis"), "{text}");
}

#[test]
fn the_pg_visualization_section_configures_the_diagram() {
    let config = RudofConfig::from_str(
        r#"
[pg.visualization]
show_ids = false
"#,
    )
    .unwrap();
    let text = visualize(config, ResultDataFormat::PlantUML);
    assert!(text.contains(r#"class "City, Metropolis""#), "{text}");
}

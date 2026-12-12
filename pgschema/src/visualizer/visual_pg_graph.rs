use crate::edge::Edge;
use crate::label_set::LabelSet;
use crate::node::Node;
use crate::node_id::NodeId;
use crate::pg::PropertyGraph;
use crate::record::Record;
use crate::visualizer::errors::PgVisualizerError;
use crate::visualizer::pg_visualizer_config::{EDGE_STEREOTYPE, NODE_STEREOTYPE, PgVisualizationConfig};
use itertools::Itertools;
use rudof_viz::{
    BoxId, Connector, ConnectorKind, Diagram, DiagramBox, DiagramRenderer, DiagramScope, Shape,
    backends::plantuml::PlantUmlBackend,
};
use std::collections::HashMap;
use std::io::Write;

/// A property graph prepared for drawing.
///
/// Each node and each edge is a class box. The title has the identifier and the labels, and
/// the only compartment has one `key: value1, value2` line per key. An edge box sits between
/// the boxes of its source and its target, with an arrow from the source to the edge box and
/// another from the edge box to the target.
pub struct VisualPGGraph<'a> {
    pg: &'a PropertyGraph,
    config: PgVisualizationConfig,
}

impl<'a> VisualPGGraph<'a> {
    pub fn from_pg(pg: &'a PropertyGraph, config: PgVisualizationConfig) -> Self {
        VisualPGGraph { pg, config }
    }

    pub fn config(&self) -> &PgVisualizationConfig {
        &self.config
    }

    /// Builds the [`Diagram`] of the graph. Node boxes come first, sorted by name, then edge
    /// boxes in the order of [`PropertyGraph::to_yarspg`].
    pub fn to_diagram(&self) -> Diagram {
        let mut diagram = Diagram::new()
            .with_style_sheet(self.config.style_sheet())
            .with_hide_circles(true)
            .with_hide_empty_members(true);
        let mut box_ids: HashMap<&NodeId, BoxId> = HashMap::new();
        let mut next_id = 0;
        for (name, node) in self.pg.named_nodes() {
            let id = BoxId::new(next_id);
            next_id += 1;
            box_ids.insert(&node.id, id);
            diagram.add_box(self.node_box(id, name, node));
        }
        for (name, edge) in self.pg.named_edges() {
            let (Some(source), Some(target)) = (box_ids.get(edge.source()), box_ids.get(edge.target())) else {
                continue;
            };
            let id = BoxId::new(next_id);
            next_id += 1;
            diagram.add_box(self.edge_box(id, name, edge));
            diagram.add_connector(Connector::new(*source, id, ConnectorKind::Association));
            diagram.add_connector(Connector::new(id, *target, ConnectorKind::Association));
        }
        diagram
    }

    fn node_box(&self, id: BoxId, name: &str, node: &Node) -> DiagramBox {
        DiagramBox::new(id, Shape::Class, self.title(Some(name), node.labels()))
            .with_stereotype(NODE_STEREOTYPE)
            .with_compartments(record_compartments(node.content()))
    }

    fn edge_box(&self, id: BoxId, name: Option<&str>, edge: &Edge) -> DiagramBox {
        DiagramBox::new(id, Shape::Class, self.title(name, edge.labels()))
            .with_stereotype(EDGE_STEREOTYPE)
            .with_compartments(record_compartments(edge.content()))
    }

    /// `id : Label1, Label2` in UML object notation, without the identifier if it is hidden or
    /// missing, and without the colon if there are no labels.
    fn title(&self, name: Option<&str>, labels: &LabelSet) -> String {
        let labels = labels.iter().join(", ");
        match name.filter(|_| self.config.show_ids()) {
            Some(name) if labels.is_empty() => name.to_owned(),
            Some(name) => format!("{name} : {labels}"),
            None if labels.is_empty() => " ".to_owned(),
            None => labels,
        }
    }

    /// Renders the graph as PlantUML text, with the settings of `viz_config`.
    ///
    /// `mode` is ignored: property graphs are always drawn in full.
    pub fn as_plantuml<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), PgVisualizerError> {
        PlantUmlBackend::default()
            .with_config(viz_config.clone())
            .render(&self.to_diagram(), writer)?;
        Ok(())
    }

    /// Renders the graph to an image with `engine`, with the settings of `viz_config`.
    ///
    /// `mode` is ignored. `plantuml_path` is only used when `engine` is PlantUML. Always fails
    /// on `wasm`, where the external renderers cannot run.
    pub fn as_image<W: Write, P: AsRef<std::path::Path>>(
        &self,
        writer: &mut W,
        image_format: rudof_viz::ImageFormat,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
        plantuml_path: P,
    ) -> Result<(), PgVisualizerError> {
        rudof_viz::render_image_with_config(
            &self.to_diagram(),
            image_format,
            engine,
            viz_config,
            plantuml_path.as_ref(),
            writer,
        )?;
        Ok(())
    }

    /// Renders the graph as a standalone, interactive HTML page with `engine`, which must be
    /// interactive. Works on `wasm` too.
    pub fn as_html<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), PgVisualizerError> {
        rudof_viz::render_html_with_config(&self.to_diagram(), engine, viz_config, writer)?;
        Ok(())
    }
}

/// One compartment with a `key: v1, v2` line per key, sorted by key and by value, or no
/// compartment for an empty record. A single compartment draws one separator in every backend.
fn record_compartments(record: &Record) -> Vec<String> {
    let fields: Vec<String> = record
        .iter()
        .sorted_by_key(|(key, _)| *key)
        .map(|(key, values)| format!("{}: {}", key, values.iter().sorted().join(", ")))
        .collect();
    if fields.is_empty() {
        Vec::new()
    } else {
        vec![fields.join("\n")]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::pg_builder::PgBuilder;

    const PICTURE: &str = r#"
(n1 {Person} [ name: "Tim Berners-Lee", birthDate: 1955 ])
(n2 {City, Metropolis} [ name: "London" ])
(n3 {Country} [ name: "UK" ])
(n4 {Organization} [ name: "CERN" ])
(n1) - (r1 {birthPlace}) -> (n2)
(n2) - (r2 {country}) -> (n3)
(n1) - (r3 {employer} [ start: 1980, end: 1980 ]) -> (n4)
(n1) - (r4 {employer} [ start: 1984, end: 1994 ]) -> (n4)
"#;

    fn diagram(config: PgVisualizationConfig) -> Diagram {
        let pg = PgBuilder::new().parse_pg(PICTURE).unwrap();
        VisualPGGraph::from_pg(&pg, config).to_diagram()
    }

    fn box_titled<'d>(diagram: &'d Diagram, title: &str) -> &'d DiagramBox {
        diagram
            .boxes()
            .find(|b| b.title() == title)
            .unwrap_or_else(|| panic!("no box titled {title}"))
    }

    #[test]
    fn a_node_is_a_class_box_with_its_labels_over_its_record() {
        let diagram = diagram(PgVisualizationConfig::default());
        let city = box_titled(&diagram, "n2 : City, Metropolis");
        assert_eq!(city.shape(), Shape::Class);
        assert_eq!(city.stereotype(), Some("pg_node"));
        assert_eq!(city.compartments(), ["name: London"]);
    }

    #[test]
    fn the_fields_of_a_record_are_lines_of_one_compartment_sorted_by_key() {
        let diagram = diagram(PgVisualizationConfig::default());
        let person = box_titled(&diagram, "n1 : Person");
        assert_eq!(person.compartments(), ["birthDate: 1955\nname: Tim Berners-Lee"]);
    }

    #[test]
    fn an_edge_is_a_box_between_its_source_and_its_target() {
        let diagram = diagram(PgVisualizationConfig::default());
        let employer = box_titled(&diagram, "r3 : employer");
        assert_eq!(employer.stereotype(), Some("pg_edge"));
        assert_eq!(employer.compartments(), ["end: 1980\nstart: 1980"]);
        let person = box_titled(&diagram, "n1 : Person").id();
        let cern = box_titled(&diagram, "n4 : Organization").id();
        let arrows: Vec<(BoxId, BoxId)> = diagram.connectors().map(|c| (c.source(), c.target())).collect();
        assert!(arrows.contains(&(person, employer.id())));
        assert!(arrows.contains(&(employer.id(), cern)));
        assert_eq!(arrows.len(), 8);
    }

    #[test]
    fn an_edge_without_properties_has_no_compartment() {
        let diagram = diagram(PgVisualizationConfig::default());
        assert!(box_titled(&diagram, "r1 : birthPlace").compartments().is_empty());
    }

    #[test]
    fn the_identifiers_can_be_hidden() {
        let diagram = diagram(PgVisualizationConfig::default().with_show_ids(false));
        box_titled(&diagram, "City, Metropolis");
        assert_eq!(diagram.boxes().filter(|b| b.title() == "employer").count(), 2);
    }

    #[test]
    fn the_plantuml_output_styles_nodes_and_edges() {
        let pg = PgBuilder::new().parse_pg(PICTURE).unwrap();
        let mut out = Vec::new();
        VisualPGGraph::from_pg(&pg, PgVisualizationConfig::default())
            .as_plantuml(&mut out, &DiagramScope::all(), &rudof_viz::VizConfig::default())
            .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(r#"class "n2 : City, Metropolis""#), "{text}");
        assert!(text.contains(".pg_node"), "{text}");
        assert!(text.contains(".pg_edge"), "{text}");
    }
}

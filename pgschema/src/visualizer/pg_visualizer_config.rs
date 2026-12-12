use rudof_viz::{BoxStyle, Color, StyleRule, StyleSheet};
use serde::{Deserialize, Serialize};

/// The name of the style rule of node boxes.
pub(crate) const NODE_STEREOTYPE: &str = "pg_node";
/// The name of the style rule of edge boxes.
pub(crate) const EDGE_STEREOTYPE: &str = "pg_edge";

/// Configuration of the appearance of property graph diagrams.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub struct PgVisualizationConfig {
    /// Style of the boxes of nodes.
    #[serde(default = "PgVisualizationConfig::default_node_style")]
    pub(crate) node_style: BoxStyle,

    /// Style of the boxes of edges.
    #[serde(default = "PgVisualizationConfig::default_edge_style")]
    pub(crate) edge_style: BoxStyle,

    /// Shows the identifier of each node and edge before its labels, as in `n1 : Person`.
    #[serde(default = "PgVisualizationConfig::default_show_ids")]
    pub(crate) show_ids: bool,
}

impl PgVisualizationConfig {
    pub fn new() -> Self {
        PgVisualizationConfig {
            node_style: Self::default_node_style(),
            edge_style: Self::default_edge_style(),
            show_ids: Self::default_show_ids(),
        }
    }

    #[must_use]
    pub fn with_node_style(mut self, style: BoxStyle) -> Self {
        self.node_style = style;
        self
    }

    #[must_use]
    pub fn with_edge_style(mut self, style: BoxStyle) -> Self {
        self.edge_style = style;
        self
    }

    #[must_use]
    pub fn with_show_ids(mut self, show_ids: bool) -> Self {
        self.show_ids = show_ids;
        self
    }

    pub fn node_style(&self) -> &BoxStyle {
        &self.node_style
    }

    pub fn edge_style(&self) -> &BoxStyle {
        &self.edge_style
    }

    pub fn show_ids(&self) -> bool {
        self.show_ids
    }

    /// The style rules of node and edge boxes, named after their stereotypes.
    pub fn style_sheet(&self) -> StyleSheet {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(style_rule(NODE_STEREOTYPE, &self.node_style));
        sheet.add_rule(style_rule(EDGE_STEREOTYPE, &self.edge_style));
        sheet
    }

    fn default_node_style() -> BoxStyle {
        BoxStyle::new()
            .with_line_color(Color::Blue)
            .with_line_thickness(1)
            .with_background_color(Color::LightBlue)
            .with_round_corner(0)
    }

    fn default_edge_style() -> BoxStyle {
        BoxStyle::new()
            .with_line_color(Color::Red)
            .with_line_thickness(1)
            .with_background_color(Color::LightCoral)
            .with_round_corner(0)
    }

    fn default_show_ids() -> bool {
        true
    }
}

impl Default for PgVisualizationConfig {
    fn default() -> Self {
        Self::new()
    }
}

fn style_rule(name: &str, style: &BoxStyle) -> StyleRule {
    StyleRule::new(name)
        .with_background_color(style.background_color())
        .with_line_color(style.line_color())
        .with_line_thickness(style.line_thickness())
        .with_round_corner(style.round_corner())
        .with_line_style(style.line_style())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_configuration_keeps_the_other_defaults() {
        let config: PgVisualizationConfig = serde_json::from_str(r#"{"show_ids": false}"#).unwrap();
        assert!(!config.show_ids());
        assert_eq!(config.node_style(), PgVisualizationConfig::default().node_style());
    }
}

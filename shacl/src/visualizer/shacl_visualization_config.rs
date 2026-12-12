use rudof_viz::{BoxStyle, Color, StyleRule, StyleSheet};
use serde::{Deserialize, Serialize};

/// The name of the style rule of shape boxes.
pub(crate) const SHAPE_STEREOTYPE: &str = "shacl_shape";
/// The name of the style rule of the boxes of `sh:or`, `sh:and`, `sh:xone` and `sh:not`.
pub(crate) const LOGICAL_STEREOTYPE: &str = "shacl_logical";

/// Configuration of the appearance of SHACL shapes graph diagrams.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub struct ShaclVisualizationConfig {
    /// Style of the boxes of shapes.
    #[serde(default = "ShaclVisualizationConfig::default_shape_style")]
    pub(crate) shape_style: BoxStyle,

    /// Style of the boxes of `sh:or`, `sh:and`, `sh:xone` and `sh:not`.
    #[serde(default = "ShaclVisualizationConfig::default_logical_style")]
    pub(crate) logical_style: BoxStyle,
}

impl ShaclVisualizationConfig {
    pub fn new() -> Self {
        ShaclVisualizationConfig {
            shape_style: Self::default_shape_style(),
            logical_style: Self::default_logical_style(),
        }
    }

    #[must_use]
    pub fn with_shape_style(mut self, style: BoxStyle) -> Self {
        self.shape_style = style;
        self
    }

    #[must_use]
    pub fn with_logical_style(mut self, style: BoxStyle) -> Self {
        self.logical_style = style;
        self
    }

    pub fn shape_style(&self) -> &BoxStyle {
        &self.shape_style
    }

    pub fn logical_style(&self) -> &BoxStyle {
        &self.logical_style
    }

    /// The style rules of shape boxes and logical boxes, named after their stereotypes.
    pub fn style_sheet(&self) -> StyleSheet {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(style_rule(SHAPE_STEREOTYPE, &self.shape_style));
        sheet.add_rule(style_rule(LOGICAL_STEREOTYPE, &self.logical_style));
        sheet
    }

    fn default_shape_style() -> BoxStyle {
        BoxStyle::new()
            .with_line_color(Color::Green)
            .with_line_thickness(1)
            .with_background_color(Color::LightGreen)
            .with_round_corner(0)
    }

    fn default_logical_style() -> BoxStyle {
        BoxStyle::new()
            .with_line_color(Color::Black)
            .with_line_thickness(1)
            .with_background_color(Color::White)
            .with_round_corner(0)
    }
}

impl Default for ShaclVisualizationConfig {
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
        let config: ShaclVisualizationConfig =
            toml::from_str("[shape_style]\nbackground_color = \"yellow\"\n").unwrap();
        assert_eq!(config.shape_style().background_color(), Color::Yellow);
        assert_eq!(
            config.logical_style(),
            ShaclVisualizationConfig::default().logical_style()
        );
    }
}

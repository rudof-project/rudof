use rudof_config::TomlConfig;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::vocabs::RdfsVocab;
use rudof_viz::{ClassSkin, Color, Direction, LineType};
use serde::{Deserialize, Deserializer, Serialize};
use shex_validation::ShExConfig;
use std::{
    env,
    path::{Path, PathBuf},
};

/// The shape of the node of an operator such as `AND`.
#[derive(PartialEq, Eq, Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatorShape {
    Hexagon,
    /// A box with curved sides.
    Barrel,
    Ellipse,
    RoundedRectangle,
    Rectangle,
}

impl From<OperatorShape> for rudof_viz::Shape {
    fn from(shape: OperatorShape) -> Self {
        match shape {
            OperatorShape::Hexagon => rudof_viz::Shape::Hexagon,
            OperatorShape::Barrel => rudof_viz::Shape::Barrel,
            OperatorShape::Ellipse => rudof_viz::Shape::Ellipse,
            OperatorShape::RoundedRectangle => rudof_viz::Shape::RoundedRectangle,
            OperatorShape::Rectangle => rudof_viz::Shape::Rectangle,
        }
    }
}

/// The look of the node of an operator.
#[derive(PartialEq, Eq, Debug, Clone, Copy, Serialize)]
pub struct OperatorStyle {
    pub shape: OperatorShape,
    pub background_color: Color,
    pub line_color: Color,
    pub text_color: Color,
}

impl OperatorStyle {
    /// Reads the values of a table. The others come from `self`.
    fn read<'de, D: Deserializer<'de>>(self, deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Partial {
            shape: Option<OperatorShape>,
            background_color: Option<Color>,
            line_color: Option<Color>,
            text_color: Option<Color>,
        }
        let partial = Partial::deserialize(deserializer)?;
        Ok(OperatorStyle {
            shape: partial.shape.unwrap_or(self.shape),
            background_color: partial.background_color.unwrap_or(self.background_color),
            line_color: partial.line_color.unwrap_or(self.line_color),
            text_color: partial.text_color.unwrap_or(self.text_color),
        })
    }
}

#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShEx2UmlConfig {
    #[serde(rename = "plantuml_path")]
    pub(crate) plantuml_path: PathBuf,

    /// A list of IRIs to use as annotation labels in the generated PlantUML diagram. If empty, the default is `rdfs:label`.
    #[serde(rename = "annotation_label", skip_serializing_if = "Vec::is_empty")]
    pub(crate) annotation_label: Vec<IriS>,

    /// Whether to replace IRIs by their labels in the generated PlantUML diagram. If `None`, the default is `true`.
    #[serde(rename = "replace_iri")]
    pub(crate) replace_iri_by_label: bool,

    /// Whether to use shadowing in the generated PlantUML diagram. If `None`, the default is `true`.
    #[serde(rename = "shadowing")]
    pub(crate) shadowing: bool,

    /// The line type to use in the generated PlantUML diagram. If `None`, the default is `LineType::Polyline`.
    #[serde(rename = "line_type")]
    pub(crate) line_type: LineType,

    /// The direction of the generated PlantUML diagram. If `None`, the default is `Direction::TopToBottom`.
    #[serde(rename = "direction")]
    pub(crate) direction: Direction,

    /// Whether a small expression without shapes, such as `xsd:string OR xsd:integer`, is text
    /// inside a box. Otherwise, each operator is a node.
    #[serde(rename = "collapse_expressions")]
    pub(crate) collapse_expressions: bool,

    /// The maximum number of operands of an expression that is text.
    #[serde(rename = "max_collapsed_operands")]
    pub(crate) max_collapsed_operands: usize,

    /// The color of the keywords, such as `CLOSED`.
    #[serde(rename = "keyword_color")]
    pub(crate) keyword_color: Color,

    /// The node of `AND`.
    #[serde(rename = "and", deserialize_with = "read_and_style")]
    pub(crate) and_style: OperatorStyle,

    /// The node of `OR`.
    #[serde(rename = "or", deserialize_with = "read_or_style")]
    pub(crate) or_style: OperatorStyle,

    /// The node of `NOT`.
    #[serde(rename = "not", deserialize_with = "read_not_style")]
    pub(crate) not_style: OperatorStyle,

    /// The nodes of the groups of properties: `EACH OF` and `ONE OF`.
    #[serde(rename = "group", deserialize_with = "read_group_style")]
    pub(crate) group_style: OperatorStyle,

    /// The node of a triple with reifiers: `{| |}`.
    #[serde(rename = "reifiers", deserialize_with = "read_reifiers_style")]
    pub(crate) reifiers_style: OperatorStyle,

    /// The border/background/arrow colors for class boxes, shared by every visualization engine
    /// (PlantUML, GraphViz, ...) so they render class diagrams with a similar look.
    #[serde(rename = "class_skin")]
    pub(crate) class_skin: ClassSkin,

    /// Configuration for ShEx. If `None`, the default configuration is used.
    #[serde(rename = "shex", skip_serializing)]
    pub(crate) shex: ShExConfig,
}

impl ShEx2UmlConfig {
    pub fn new() -> Self {
        Self {
            plantuml_path: Self::default_plantuml_path(),
            annotation_label: Self::default_annotation_label(),
            replace_iri_by_label: Self::default_replace_iri_by_label(),
            shadowing: Self::default_shadowing(),
            line_type: Self::default_line_type(),
            direction: Self::default_direction(),
            collapse_expressions: Self::default_collapse_expressions(),
            max_collapsed_operands: Self::default_max_collapsed_operands(),
            keyword_color: Self::default_keyword_color(),
            and_style: Self::default_and_style(),
            or_style: Self::default_or_style(),
            not_style: Self::default_not_style(),
            group_style: Self::default_group_style(),
            reifiers_style: Self::default_reifiers_style(),
            class_skin: Self::default_class_skin(),
            shex: Self::default_shex(),
        }
    }

    #[must_use]
    pub fn with_plantuml_path<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.plantuml_path = path.as_ref().to_path_buf();
        self
    }

    #[must_use]
    pub fn with_annotation_label(mut self, label: Vec<IriS>) -> Self {
        self.annotation_label = label;
        self
    }

    #[must_use]
    pub fn with_replace_iri_by_label(mut self, flag: bool) -> Self {
        self.replace_iri_by_label = flag;
        self
    }

    #[must_use]
    pub fn with_shadowing(mut self, flag: bool) -> Self {
        self.shadowing = flag;
        self
    }

    #[must_use]
    pub fn with_line_type(mut self, line_type: LineType) -> Self {
        self.line_type = line_type;
        self
    }

    #[must_use]
    pub fn with_direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    #[must_use]
    pub fn with_collapse_expressions(mut self, flag: bool) -> Self {
        self.collapse_expressions = flag;
        self
    }

    #[must_use]
    pub fn with_max_collapsed_operands(mut self, max: usize) -> Self {
        self.max_collapsed_operands = max;
        self
    }

    #[must_use]
    pub fn with_keyword_color(mut self, color: Color) -> Self {
        self.keyword_color = color;
        self
    }

    #[must_use]
    pub fn with_and_style(mut self, style: OperatorStyle) -> Self {
        self.and_style = style;
        self
    }

    #[must_use]
    pub fn with_or_style(mut self, style: OperatorStyle) -> Self {
        self.or_style = style;
        self
    }

    #[must_use]
    pub fn with_not_style(mut self, style: OperatorStyle) -> Self {
        self.not_style = style;
        self
    }

    #[must_use]
    pub fn with_group_style(mut self, style: OperatorStyle) -> Self {
        self.group_style = style;
        self
    }

    #[must_use]
    pub fn with_reifiers_style(mut self, style: OperatorStyle) -> Self {
        self.reifiers_style = style;
        self
    }

    #[must_use]
    pub fn with_class_skin(mut self, class_skin: ClassSkin) -> Self {
        self.class_skin = class_skin;
        self
    }

    #[must_use]
    pub fn with_shex(mut self, cfg: ShExConfig) -> Self {
        self.shex = cfg;
        self
    }
}

impl ShEx2UmlConfig {
    pub fn plantuml_path(&self) -> &PathBuf {
        &self.plantuml_path
    }
    pub fn annotation_label(&self) -> Vec<&IriS> {
        self.annotation_label.iter().collect()
    }
    pub fn replace_iri_by_label(&self) -> bool {
        self.replace_iri_by_label
    }
    pub fn shadowing(&self) -> bool {
        self.shadowing
    }
    pub fn line_type(&self) -> &LineType {
        &self.line_type
    }
    pub fn direction(&self) -> &Direction {
        &self.direction
    }
    pub fn collapse_expressions(&self) -> bool {
        self.collapse_expressions
    }
    pub fn max_collapsed_operands(&self) -> usize {
        self.max_collapsed_operands
    }
    pub fn keyword_color(&self) -> Color {
        self.keyword_color
    }
    /// The style of the node with a title.
    pub(crate) fn operator_style(&self, title: &str) -> OperatorStyle {
        match title {
            super::coshamo2uml::AND => self.and_style,
            super::coshamo2uml::OR => self.or_style,
            super::coshamo2uml::NOT => self.not_style,
            super::coshamo2uml::REIFIERS => self.reifiers_style,
            _ => self.group_style,
        }
    }
    pub fn class_skin(&self) -> &ClassSkin {
        &self.class_skin
    }
    pub fn shex(&self) -> &ShExConfig {
        &self.shex
    }
}

/// Serde stuff
#[rustfmt::skip]
impl ShEx2UmlConfig {
    #[inline] fn default_plantuml_path() -> PathBuf { discover_puml_path(None) }
    #[inline] fn default_annotation_label() -> Vec<IriS> { vec![RdfsVocab::rdfs_label()] }
    #[inline] fn default_replace_iri_by_label() -> bool { false }
    #[inline] fn default_shadowing() -> bool { true }
    #[inline] fn default_line_type() -> LineType { LineType::default() }
    #[inline] fn default_direction() -> Direction { Direction::default() }
    #[inline] fn default_collapse_expressions() -> bool { true }
    #[inline] fn default_max_collapsed_operands() -> usize { 4 }
    #[inline] fn default_keyword_color() -> Color { Color::Rgb(0x1F, 0x5F, 0x9F) }
    #[inline] fn default_and_style() -> OperatorStyle {
        operator_style(OperatorShape::Hexagon, Color::Rgb(0x15, 0x60, 0x82), Color::Rgb(0x04, 0x24, 0x33))
    }
    #[inline] fn default_or_style() -> OperatorStyle {
        operator_style(OperatorShape::Barrel, Color::Rgb(0xE9, 0x71, 0x32), Color::Rgb(0x7F, 0x35, 0x0F))
    }
    #[inline] fn default_not_style() -> OperatorStyle {
        operator_style(OperatorShape::RoundedRectangle, Color::Rgb(0xC0, 0, 0), Color::Rgb(0x60, 0, 0))
    }
    #[inline] fn default_group_style() -> OperatorStyle {
        operator_style(OperatorShape::Ellipse, Color::Rgb(0x59, 0x59, 0x59), Color::Black)
    }
    #[inline] fn default_reifiers_style() -> OperatorStyle {
        operator_style(OperatorShape::Ellipse, Color::Rgb(0x6A, 0x3D, 0x9A), Color::Rgb(0x35, 0x1E, 0x4D))
    }
    #[inline] fn default_class_skin() -> ClassSkin {
        ClassSkin { border_color: Color::Black, background_color: Color::LightBlue, arrow_color: Color::Black }
    }
    #[inline] fn default_shex() -> ShExConfig { ShExConfig::default() }
}

fn operator_style(shape: OperatorShape, background_color: Color, line_color: Color) -> OperatorStyle {
    OperatorStyle {
        shape,
        background_color,
        line_color,
        text_color: Color::White,
    }
}

fn read_reifiers_style<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OperatorStyle, D::Error> {
    ShEx2UmlConfig::default_reifiers_style().read(deserializer)
}

fn read_and_style<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OperatorStyle, D::Error> {
    ShEx2UmlConfig::default_and_style().read(deserializer)
}

fn read_or_style<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OperatorStyle, D::Error> {
    ShEx2UmlConfig::default_or_style().read(deserializer)
}

fn read_not_style<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OperatorStyle, D::Error> {
    ShEx2UmlConfig::default_not_style().read(deserializer)
}

fn read_group_style<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OperatorStyle, D::Error> {
    ShEx2UmlConfig::default_group_style().read(deserializer)
}

impl Default for ShEx2UmlConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl TomlConfig for ShEx2UmlConfig {}

fn discover_puml_path(path: Option<PathBuf>) -> PathBuf {
    path.unwrap_or_else(|| match env::var("PLANTUML") {
        Ok(value) => Path::new(value.as_str()).to_path_buf(),
        Err(_) => Path::new("plantuml.jar").to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::{OperatorShape, OperatorStyle, ShEx2UmlConfig};
    use rudof_config::TomlConfig;
    use rudof_viz::Color;

    #[test]
    fn defaults() {
        let c = ShEx2UmlConfig::default();
        assert_eq!(c.replace_iri_by_label(), ShEx2UmlConfig::default_replace_iri_by_label());
        assert_eq!(c.shadowing(), ShEx2UmlConfig::default_shadowing());
        assert_eq!(c.class_skin(), &ShEx2UmlConfig::default_class_skin());
    }

    #[test]
    fn default_class_skin_is_not_flat_black_and_white() {
        // Both PlantUML and GraphViz read this same value, so it's what keeps their default
        // output visually similar instead of one being shaded and the other flat white.
        let skin = ShEx2UmlConfig::default_class_skin();
        assert_ne!(skin.background_color, rudof_viz::Color::White);
    }

    #[test]
    fn class_skin_is_customizable() {
        let custom = rudof_viz::ClassSkin {
            border_color: rudof_viz::Color::Red,
            background_color: rudof_viz::Color::Yellow,
            arrow_color: rudof_viz::Color::Red,
        };
        let c = ShEx2UmlConfig::default().with_class_skin(custom);
        assert_eq!(c.class_skin(), &custom);
    }

    #[test]
    fn the_style_of_an_operator_is_customizable() {
        let toml = "
            collapse_expressions = false
            keyword_color = \"red\"
            [and]
            shape = \"ellipse\"
            background_color = \"#102030\"
            [reifiers]
            shape = \"rectangle\"
        ";
        let config = ShEx2UmlConfig::from_toml_str(toml).unwrap();
        let default = ShEx2UmlConfig::default();
        assert!(default.collapse_expressions() && !config.collapse_expressions());
        assert_eq!(config.keyword_color(), Color::Red);
        let expected = OperatorStyle {
            shape: OperatorShape::Ellipse,
            background_color: Color::Rgb(0x10, 0x20, 0x30),
            ..default.operator_style("AND")
        };
        assert_eq!(config.operator_style("AND"), expected);
        assert_eq!(config.operator_style("OR"), default.operator_style("OR"));
        assert_eq!(config.operator_style("{| |}").shape, OperatorShape::Rectangle);
        let again = ShEx2UmlConfig::from_toml_str(&config.to_toml_string().unwrap()).unwrap();
        assert_eq!(again, config);
        for wrong in [
            "[or]\nshape = \"star\"",
            "[or]\ncolor = \"red\"",
            "keyword_color = \"orange\"",
        ] {
            assert!(ShEx2UmlConfig::from_toml_str(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn partial_toml_fills_remaining_defaults() {
        let c = ShEx2UmlConfig::from_toml_str(r#"replace_iri = true"#).unwrap();
        assert!(c.replace_iri_by_label());
        assert_eq!(c.shadowing(), ShEx2UmlConfig::default_shadowing());
    }

    #[test]
    fn toml_round_trip() {
        let c = ShEx2UmlConfig::default().with_replace_iri_by_label(true);
        let s = c.to_toml_string().unwrap();
        let d = ShEx2UmlConfig::from_toml_str(&s).unwrap();
        assert_eq!(c, d);
    }

    #[test]
    fn class_skin_toml_round_trip() {
        let c = ShEx2UmlConfig::default().with_class_skin(rudof_viz::ClassSkin {
            border_color: rudof_viz::Color::Red,
            background_color: rudof_viz::Color::Yellow,
            arrow_color: rudof_viz::Color::Red,
        });
        let s = c.to_toml_string().unwrap();
        let d = ShEx2UmlConfig::from_toml_str(&s).unwrap();
        assert_eq!(c, d);
    }

    /// The default `plantuml_path` must come from the `PLANTUML` env var:
    /// that's the variable documented for users (README, `docs/`, MCP setup)
    /// and referenced by the CLI's own error messages when the jar can't be
    /// found. It previously read a stale `RUDOF_PUML` var that no docs or
    /// error message ever mentioned, so setting `PLANTUML` was silently
    /// ignored.
    ///
    /// Both assertions live in one test (rather than two) so they can't race
    /// on the shared `PLANTUML` process env var if run in parallel with each
    /// other; no other test in this crate touches that var.
    #[test]
    fn plantuml_path_is_read_from_the_plantuml_env_var() {
        // SAFETY: test-only mutation of the process environment, scoped to
        // this single test.
        unsafe {
            std::env::remove_var("PLANTUML");
        }
        assert_eq!(
            super::discover_puml_path(None),
            std::path::PathBuf::from("plantuml.jar")
        );

        // SAFETY: test-only mutation of the process environment, scoped to
        // this single test.
        unsafe {
            std::env::set_var("PLANTUML", "/tmp/my-plantuml.jar");
        }
        assert_eq!(
            super::discover_puml_path(None),
            std::path::PathBuf::from("/tmp/my-plantuml.jar")
        );

        // SAFETY: test-only mutation of the process environment, scoped to
        // this single test.
        unsafe {
            std::env::remove_var("PLANTUML");
        }
    }
}

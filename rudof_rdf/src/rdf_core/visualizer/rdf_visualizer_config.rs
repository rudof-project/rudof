use rudof_viz::{
    ArrowStyle, BoxStyle as NodeStyle, Color, LineStyle, Shape as UmlShape, StyleRule, StyleSheet, TripleOutline,
};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Which predicates are nodes of the graph, and not labels of the arrows.
#[derive(Serialize, Deserialize, PartialEq, Eq, Debug, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum PredicateNodes {
    #[default]
    None,
    All,
    /// Only the predicates that are also the subject or the object of a triple. A common predicate
    /// such as `rdf:type` then does not join most of the nodes.
    Described,
}

impl FromStr for PredicateNodes {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "none" => Ok(PredicateNodes::None),
            "all" => Ok(PredicateNodes::All),
            "described" => Ok(PredicateNodes::Described),
            other => Err(format!("Unknown predicate nodes '{other}'. Use none, all or described")),
        }
    }
}

/// Configuration object controlling the visual appearance of RDF graphs.
///
/// This struct allows customization of node and edge styles, labels, and shapes for different RDF term types.
/// All fields are optional and will fall back to default values if not specified.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub struct RDFVisualizationConfig {
    // === URI node styling ===
    #[serde(rename = "uri_style", default = "RDFVisualizationConfig::default_uri_style")]
    pub(crate) uri_style: NodeStyle,

    // === Blank node styling ===
    #[serde(rename = "bnode_style", default = "RDFVisualizationConfig::default_bnode_style")]
    pub(crate) bnode_style: NodeStyle,

    // === Literal node styling ===
    #[serde(rename = "literal_style", default = "RDFVisualizationConfig::default_literal_style")]
    pub(crate) literal_style: NodeStyle,

    /// Draws the numbers and booleans as Turtle writes them, for example `1984` instead of
    /// `"1984"^^xsd:integer`.
    #[serde(
        rename = "short_literals",
        default = "RDFVisualizationConfig::default_short_literals"
    )]
    pub(crate) short_literals: bool,

    /// The predicates that are nodes, so the triples with the same predicate are joined.
    #[serde(rename = "predicate_nodes", default)]
    pub(crate) predicate_nodes: PredicateNodes,

    // === Reifier node styling ===
    #[serde(rename = "reifier_style", default = "RDFVisualizationConfig::default_reifier_style")]
    pub(crate) reifier_style: NodeStyle,

    // === Asserted triple term styling ===
    #[serde(
        rename = "asserted_style",
        default = "RDFVisualizationConfig::default_asserted_style"
    )]
    pub(crate) asserted_style: NodeStyle,

    // === Non-asserted triple term styling ===
    #[serde(
        rename = "non_asserted_style",
        default = "RDFVisualizationConfig::default_non_asserted_style"
    )]
    pub(crate) non_asserted_style: NodeStyle,

    // === Triple terms ===
    /// Draws each triple term as one compound box with its subject, predicate and object inside.
    /// A triple term whose predicate is the subject of other triples keeps the separate boxes.
    #[serde(
        rename = "embed_triple_terms",
        default = "RDFVisualizationConfig::default_embed_triple_terms"
    )]
    pub(crate) embed_triple_terms: bool,
    /// Draws a reifier as the box of the triple term that it reifies, if it reifies only that
    /// triple term, is its only reifier, and is the subject or object of other triples.
    #[serde(rename = "merge_reifiers", default)]
    pub(crate) merge_reifiers: bool,
    /// Draws a reifier on the border of the box of the triple term that it reifies. It needs
    /// `embed_triple_terms`, and it goes before `merge_reifiers`. If unset, it is the opposite of
    /// `merge_reifiers`.
    #[serde(rename = "attach_reifiers", default, skip_serializing_if = "Option::is_none")]
    pub(crate) attach_reifiers: Option<bool>,
    /// Shape of the reifiers on the border of a triple term.
    #[serde(rename = "reifier_shape", default = "RDFVisualizationConfig::default_reifier_shape")]
    pub(crate) reifier_shape: UmlShape,
    /// Style of the box of an embedded asserted triple term.
    #[serde(
        rename = "asserted_triple_term_style",
        default = "RDFVisualizationConfig::default_asserted_triple_term_style"
    )]
    pub(crate) asserted_triple_term_style: NodeStyle,
    /// Style of the box of an embedded non-asserted triple term.
    #[serde(
        rename = "non_asserted_triple_term_style",
        default = "RDFVisualizationConfig::default_non_asserted_triple_term_style"
    )]
    pub(crate) non_asserted_triple_term_style: NodeStyle,
    /// Outline of the box of an embedded asserted triple term.
    #[serde(rename = "asserted_triple_term_outline", default)]
    pub(crate) asserted_triple_term_outline: TripleOutline,
    /// Outline of the box of an embedded non-asserted triple term.
    #[serde(rename = "non_asserted_triple_term_outline", default)]
    pub(crate) non_asserted_triple_term_outline: TripleOutline,

    // === Named graphs ===
    /// Style of the figure around the triples of a named graph.
    #[serde(
        rename = "named_graph_style",
        default = "RDFVisualizationConfig::default_named_graph_style"
    )]
    pub(crate) named_graph_style: NodeStyle,
    /// Outline of the figure around the triples of a named graph.
    #[serde(rename = "named_graph_outline", default)]
    pub(crate) named_graph_outline: TripleOutline,
    /// Style of the name of a named graph, on the border of its figure.
    #[serde(
        rename = "graph_name_style",
        default = "RDFVisualizationConfig::default_graph_name_style"
    )]
    pub(crate) graph_name_style: NodeStyle,
    /// Shape of the name of a named graph.
    #[serde(
        rename = "graph_name_shape",
        default = "RDFVisualizationConfig::default_graph_name_shape"
    )]
    pub(crate) graph_name_shape: UmlShape,

    // === Labels and shapes ===
    /// Label for subject triple term.
    #[serde(rename = "subject_label", default = "RDFVisualizationConfig::default_subject_label")]
    pub(crate) triple_term_subject_label: String,
    /// Label for predicate triple term.
    #[serde(
        rename = "predicate_label",
        default = "RDFVisualizationConfig::default_predicate_label"
    )]
    pub(crate) triple_term_predicate_label: String,
    /// Label for object triple term.
    #[serde(rename = "object_label", default = "RDFVisualizationConfig::default_object_label")]
    pub(crate) triple_term_object_label: String,
    /// Label for reification.
    #[serde(rename = "reifies_label", default = "RDFVisualizationConfig::default_reifies_label")]
    pub(crate) reifies_label: String,
    /// Shape for unasserted triple.
    #[serde(
        rename = "unasserted_triple_shape",
        default = "RDFVisualizationConfig::default_unasserted_triple_shape"
    )]
    pub(crate) unasserted_triple_shape: UmlShape,
    /// Shape for asserted triple.
    #[serde(
        rename = "asserted_triple_shape",
        default = "RDFVisualizationConfig::default_asserted_triple_shape"
    )]
    pub(crate) asserted_triple_shape: UmlShape,

    // === Arrow styles ===
    /// Arrow style for subject.
    #[serde(
        rename = "subject_arrow_style",
        default = "RDFVisualizationConfig::default_subject_arrow_style"
    )]
    pub(crate) subject_arrow_style: ArrowStyle,
    /// Arrow style for predicate.
    #[serde(
        rename = "predicate_arrow_style",
        default = "RDFVisualizationConfig::default_predicate_arrow_style"
    )]
    pub(crate) predicate_arrow_style: ArrowStyle,
    /// Arrow style for object.
    #[serde(
        rename = "object_arrow_style",
        default = "RDFVisualizationConfig::default_object_arrow_style"
    )]
    pub(crate) object_arrow_style: ArrowStyle,

    // === Text for subject, predicate, object ===
    /// Text for subject.
    #[serde(rename = "subject_text", default = "RDFVisualizationConfig::default_subject_text")]
    pub(crate) subject_text: String,
    /// Text for predicate.
    #[serde(
        rename = "predicate_text",
        default = "RDFVisualizationConfig::default_predicate_text"
    )]
    pub(crate) predicate_text: String,
    /// Text for object.
    #[serde(rename = "object_text", default = "RDFVisualizationConfig::default_object_text")]
    pub(crate) object_text: String,
}

/// Serde stuff
#[rustfmt::skip]
impl RDFVisualizationConfig {
    #[inline] fn default_uri_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Blue)
            .with_line_thickness(1)
            .with_background_color(Color::White)
            .with_round_corner(25)
    }
    #[inline] fn default_bnode_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Blue)
            .with_line_thickness(1)
            .with_background_color(Color::Gray)
            .with_round_corner(25)
    }
    #[inline] fn default_literal_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Black)
            .with_line_thickness(1)
            .with_background_color(Color::Cyan)
            .with_round_corner(0)
    }
    #[inline] fn default_reifier_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Black)
            .with_line_thickness(1)
            .with_background_color(Color::Rgb(0x15, 0x60, 0x82))
            .with_round_corner(0)
    }
    #[inline] fn default_short_literals() -> bool { true }
    #[inline] fn default_embed_triple_terms() -> bool { true }
    #[inline] fn default_reifier_shape() -> UmlShape { UmlShape::Hexagon }
    #[inline] fn default_asserted_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Black)
            .with_line_thickness(2)
            .with_background_color(Color::White)
            .with_round_corner(0)
    }
    #[inline] fn default_non_asserted_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Blue)
            .with_line_thickness(2)
            .with_background_color(Color::White)
            .with_round_corner(0)
            .with_line_style(LineStyle::Dashed)
    }

    #[inline] fn default_asserted_triple_term_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Blue)
            .with_line_thickness(1)
            .with_background_color(Color::LightBlue)
            .with_round_corner(10)
    }
    #[inline] fn default_non_asserted_triple_term_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Gray)
            .with_line_thickness(1)
            .with_background_color(Color::LightGray)
            .with_round_corner(10)
            .with_line_style(LineStyle::Dashed)
    }

    #[inline] fn default_named_graph_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Rgb(0x2E, 0x7D, 0x32))
            .with_line_thickness(1)
            .with_background_color(Color::Rgb(0xF1, 0xF8, 0xE9))
            .with_round_corner(10)
    }
    #[inline] fn default_graph_name_style() -> NodeStyle {
        NodeStyle::new()
            .with_line_color(Color::Black)
            .with_line_thickness(1)
            .with_background_color(Color::Rgb(0x2E, 0x7D, 0x32))
            .with_round_corner(10)
    }
    #[inline] fn default_graph_name_shape() -> UmlShape { UmlShape::RoundedRectangle }

    #[inline] fn default_subject_label() -> String { "subject".to_owned() }
    #[inline] fn default_predicate_label() -> String { "predicate".to_owned() }
    #[inline] fn default_object_label() -> String { "object".to_owned() }
    #[inline] fn default_reifies_label() -> String { "reifies".to_owned() }

    #[inline] fn default_unasserted_triple_shape() -> UmlShape { UmlShape::Cloud }
    #[inline] fn default_asserted_triple_shape() -> UmlShape { UmlShape::Rectangle }

    #[inline] fn default_subject_arrow_style() -> ArrowStyle {
        ArrowStyle::new()
            .with_line_color(Color::Blue)
            .with_text_color(Color::Blue)
            .with_line_thickness(LineStyle::Dashed)
    }
    #[inline] fn default_predicate_arrow_style() -> ArrowStyle {
        ArrowStyle::new()
            .with_line_color(Color::Red)
            .with_text_color(Color::Red)
            .with_line_thickness(LineStyle::Dashed)
    }
    #[inline] fn default_object_arrow_style() -> ArrowStyle {
        ArrowStyle::new()
            .with_line_color(Color::Green)
            .with_text_color(Color::Green)
            .with_line_thickness(LineStyle::Dashed)
    }

    #[inline] fn default_subject_text() -> String { "subj".to_owned() }
    #[inline] fn default_predicate_text() -> String { "pred".to_owned() }
    #[inline] fn default_object_text() -> String { "obj".to_owned() }
}

impl RDFVisualizationConfig {
    /// Creates a new configuration with default values.
    pub fn new() -> Self {
        Self {
            asserted_style: Self::default_asserted_style(),
            uri_style: Self::default_uri_style(),
            bnode_style: Self::default_bnode_style(),
            literal_style: Self::default_literal_style(),
            short_literals: Self::default_short_literals(),
            predicate_nodes: PredicateNodes::default(),
            non_asserted_style: Self::default_non_asserted_style(),
            reifier_style: Self::default_reifier_style(),

            embed_triple_terms: Self::default_embed_triple_terms(),
            merge_reifiers: false,
            attach_reifiers: None,
            reifier_shape: Self::default_reifier_shape(),
            asserted_triple_term_style: Self::default_asserted_triple_term_style(),
            non_asserted_triple_term_style: Self::default_non_asserted_triple_term_style(),
            asserted_triple_term_outline: TripleOutline::default(),
            non_asserted_triple_term_outline: TripleOutline::default(),

            named_graph_style: Self::default_named_graph_style(),
            named_graph_outline: TripleOutline::default(),
            graph_name_style: Self::default_graph_name_style(),
            graph_name_shape: Self::default_graph_name_shape(),

            triple_term_subject_label: Self::default_subject_label(),
            triple_term_predicate_label: Self::default_predicate_label(),
            triple_term_object_label: Self::default_object_label(),
            reifies_label: Self::default_reifies_label(),

            unasserted_triple_shape: Self::default_unasserted_triple_shape(),
            asserted_triple_shape: Self::default_asserted_triple_shape(),

            subject_arrow_style: Self::default_subject_arrow_style(),
            predicate_arrow_style: Self::default_predicate_arrow_style(),
            object_arrow_style: Self::default_object_arrow_style(),

            subject_text: Self::default_subject_text(),
            predicate_text: Self::default_predicate_text(),
            object_text: Self::default_object_text(),
        }
    }

    /// Sets the asserted nodes style
    #[must_use]
    pub fn with_asserted(mut self, style: NodeStyle) -> Self {
        self.asserted_style = style;
        self
    }

    /// Sets the uri nodes style
    #[must_use]
    pub fn with_uri(mut self, style: NodeStyle) -> Self {
        self.uri_style = style;
        self
    }

    /// Sets the blank nodes style
    #[must_use]
    pub fn with_bnode(mut self, style: NodeStyle) -> Self {
        self.bnode_style = style;
        self
    }

    /// Sets the literal nodes style
    #[must_use]
    pub fn with_literal(mut self, style: NodeStyle) -> Self {
        self.literal_style = style;
        self
    }

    /// Draws the numbers and booleans without their datatype, as Turtle writes them
    #[must_use]
    pub fn with_short_literals(mut self, short: bool) -> Self {
        self.short_literals = short;
        self
    }

    /// Sets which predicates are nodes of the graph
    #[must_use]
    pub fn with_predicate_nodes(mut self, nodes: PredicateNodes) -> Self {
        self.predicate_nodes = nodes;
        self
    }

    /// Sets the non asserted nodes style
    #[must_use]
    pub fn with_non_asserted(mut self, style: NodeStyle) -> Self {
        self.non_asserted_style = style;
        self
    }

    /// Sets the reifier nodes style
    #[must_use]
    pub fn with_reifier(mut self, style: NodeStyle) -> Self {
        self.reifier_style = style;
        self
    }

    /// Draws each triple term as one compound box with its subject, predicate and object inside
    #[must_use]
    pub fn with_embed_triple_terms(mut self, embed: bool) -> Self {
        self.embed_triple_terms = embed;
        self
    }

    /// Draws a reifier with other triples as the box of the triple term that it reifies
    #[must_use]
    pub fn with_merge_reifiers(mut self, merge: bool) -> Self {
        self.merge_reifiers = merge;
        self
    }

    /// Draws a reifier on the border of the box of the triple term that it reifies
    #[must_use]
    pub fn with_attach_reifiers(mut self, attach: bool) -> Self {
        self.attach_reifiers = Some(attach);
        self
    }

    /// Sets the shape of the reifiers on the border of a triple term
    #[must_use]
    pub fn with_reifier_shape(mut self, shape: UmlShape) -> Self {
        self.reifier_shape = shape;
        self
    }

    /// Sets the style of the box of an embedded asserted triple term
    #[must_use]
    pub fn with_asserted_triple_term_style(mut self, style: NodeStyle) -> Self {
        self.asserted_triple_term_style = style;
        self
    }

    /// Sets the style of the box of an embedded non-asserted triple term
    #[must_use]
    pub fn with_non_asserted_triple_term_style(mut self, style: NodeStyle) -> Self {
        self.non_asserted_triple_term_style = style;
        self
    }

    /// Sets the outline of the box of an embedded asserted triple term
    #[must_use]
    pub fn with_asserted_triple_term_outline(mut self, outline: TripleOutline) -> Self {
        self.asserted_triple_term_outline = outline;
        self
    }

    /// Sets the outline of the box of an embedded non-asserted triple term
    #[must_use]
    pub fn with_non_asserted_triple_term_outline(mut self, outline: TripleOutline) -> Self {
        self.non_asserted_triple_term_outline = outline;
        self
    }

    /// Sets the style of the figure around the triples of a named graph
    #[must_use]
    pub fn with_named_graph_style(mut self, style: NodeStyle) -> Self {
        self.named_graph_style = style;
        self
    }

    /// Sets the outline of the figure around the triples of a named graph
    #[must_use]
    pub fn with_named_graph_outline(mut self, outline: TripleOutline) -> Self {
        self.named_graph_outline = outline;
        self
    }

    /// Sets the style of the names of the named graphs
    #[must_use]
    pub fn with_graph_name_style(mut self, style: NodeStyle) -> Self {
        self.graph_name_style = style;
        self
    }

    /// Sets the shape of the names of the named graphs
    #[must_use]
    pub fn with_graph_name_shape(mut self, shape: UmlShape) -> Self {
        self.graph_name_shape = shape;
        self
    }

    /// Sets the subject triple term label
    #[must_use]
    pub fn with_triple_term_subject_label(mut self, label: String) -> Self {
        self.triple_term_subject_label = label;
        self
    }

    /// Sets the predicate triple term label
    #[must_use]
    pub fn with_triple_term_predicate_label(mut self, label: String) -> Self {
        self.triple_term_predicate_label = label;
        self
    }

    /// Sets the object triple term label
    #[must_use]
    pub fn with_triple_term_object_label(mut self, label: String) -> Self {
        self.triple_term_object_label = label;
        self
    }

    /// Sets the reification label
    #[must_use]
    pub fn with_reifies_label(mut self, label: String) -> Self {
        self.reifies_label = label;
        self
    }

    /// Sets the unasserted triples shape
    #[must_use]
    pub fn with_unasserted_triple_shapes(mut self, shape: UmlShape) -> Self {
        self.unasserted_triple_shape = shape;
        self
    }

    /// Sets the asserted triples shape
    #[must_use]
    pub fn with_asserted_triple_shapes(mut self, shape: UmlShape) -> Self {
        self.asserted_triple_shape = shape;
        self
    }

    // Sets the subject arrow style
    #[must_use]
    pub fn with_subject_arrow_style(mut self, style: ArrowStyle) -> Self {
        self.subject_arrow_style = style;
        self
    }

    /// Sets the predicate arrow style
    #[must_use]
    pub fn with_predicate_arrow_style(mut self, style: ArrowStyle) -> Self {
        self.predicate_arrow_style = style;
        self
    }

    /// Sets the object arrow style
    #[must_use]
    pub fn with_object_arrow_style(mut self, style: ArrowStyle) -> Self {
        self.object_arrow_style = style;
        self
    }

    /// Sets the subject text
    #[must_use]
    pub fn with_subject_text(mut self, text: String) -> Self {
        self.subject_text = text;
        self
    }

    /// Sets the predicate text
    #[must_use]
    pub fn with_predicate_text(mut self, text: String) -> Self {
        self.predicate_text = text;
        self
    }

    /// Sets the object text
    #[must_use]
    pub fn with_object_text(mut self, text: String) -> Self {
        self.object_text = text;
        self
    }
}

impl RDFVisualizationConfig {
    /// Gets the uri nodes style
    pub fn uri_style(&self) -> &NodeStyle {
        &self.uri_style
    }

    /// Gets the blank nodes style
    pub fn bnode_style(&self) -> &NodeStyle {
        &self.bnode_style
    }

    /// Gets the literal nodes style
    pub fn literal_style(&self) -> &NodeStyle {
        &self.literal_style
    }

    /// Whether numbers and booleans are drawn without their datatype
    pub fn short_literals(&self) -> bool {
        self.short_literals
    }

    /// Which predicates are nodes of the graph
    pub fn predicate_nodes(&self) -> PredicateNodes {
        self.predicate_nodes
    }

    /// Gets the reifier nodes style
    pub fn reifier_style(&self) -> &NodeStyle {
        &self.reifier_style
    }

    /// Gets the asserted nodes style
    pub fn asserted_style(&self) -> &NodeStyle {
        &self.asserted_style
    }

    /// Gets the non asserted nodes style
    pub fn non_asserted_style(&self) -> &NodeStyle {
        &self.non_asserted_style
    }

    /// Whether triple terms are drawn as compound boxes
    pub fn embed_triple_terms(&self) -> bool {
        self.embed_triple_terms
    }

    /// Whether a reifier with other triples is drawn as the box of the triple term it reifies
    pub fn merge_reifiers(&self) -> bool {
        self.merge_reifiers
    }

    /// Whether a reifier is drawn on the border of the box of the triple term that it reifies
    pub fn attach_reifiers(&self) -> bool {
        self.attach_reifiers.unwrap_or(!self.merge_reifiers)
    }

    /// Gets the shape of the reifiers on the border of a triple term
    pub fn reifier_shape(&self) -> &UmlShape {
        &self.reifier_shape
    }

    /// Gets the style of the box of an embedded asserted triple term
    pub fn asserted_triple_term_style(&self) -> &NodeStyle {
        &self.asserted_triple_term_style
    }

    /// Gets the style of the box of an embedded non-asserted triple term
    pub fn non_asserted_triple_term_style(&self) -> &NodeStyle {
        &self.non_asserted_triple_term_style
    }

    /// Gets the outline of the box of an embedded asserted triple term
    pub fn asserted_triple_term_outline(&self) -> TripleOutline {
        self.asserted_triple_term_outline
    }

    /// Gets the outline of the box of an embedded non-asserted triple term
    pub fn non_asserted_triple_term_outline(&self) -> TripleOutline {
        self.non_asserted_triple_term_outline
    }

    /// Gets the style of the figure around the triples of a named graph
    pub fn named_graph_style(&self) -> &NodeStyle {
        &self.named_graph_style
    }

    /// Gets the outline of the figure around the triples of a named graph
    pub fn named_graph_outline(&self) -> TripleOutline {
        self.named_graph_outline
    }

    /// Gets the style of the names of the named graphs
    pub fn graph_name_style(&self) -> &NodeStyle {
        &self.graph_name_style
    }

    /// Gets the shape of the names of the named graphs
    pub fn graph_name_shape(&self) -> &UmlShape {
        &self.graph_name_shape
    }

    /// Gets the subject triple term label
    pub fn triple_term_subject_label(&self) -> &String {
        &self.triple_term_subject_label
    }

    /// Gets the predicate triple term label
    pub fn triple_term_predicate_label(&self) -> &String {
        &self.triple_term_predicate_label
    }

    /// Gets the object triple term label
    pub fn triple_term_object_label(&self) -> &String {
        &self.triple_term_object_label
    }

    /// Gets the reification label
    pub fn reifies_label(&self) -> &String {
        &self.reifies_label
    }

    /// Gets the unasserted triples shape
    pub fn unasserted_triple_shape(&self) -> &UmlShape {
        &self.unasserted_triple_shape
    }

    /// Gets the asserted triples shape
    pub fn asserted_triple_shape(&self) -> &UmlShape {
        &self.asserted_triple_shape
    }

    /// Gets the subject arrow style
    pub fn subject_arrow_style(&self) -> &ArrowStyle {
        &self.subject_arrow_style
    }

    /// Gets the predicate arrow style
    pub fn predicate_arrow_style(&self) -> &ArrowStyle {
        &self.predicate_arrow_style
    }

    /// Gets the object arrow style
    pub fn object_arrow_style(&self) -> &ArrowStyle {
        &self.object_arrow_style
    }

    /// Gets the subject text
    pub fn subject_text(&self) -> &String {
        &self.subject_text
    }

    /// Gets the predicate text
    pub fn predicate_text(&self) -> &String {
        &self.predicate_text
    }

    /// Gets the object text
    pub fn object_text(&self) -> &String {
        &self.object_text
    }

    /// Builds the [`StyleSheet`] rudof_viz needs to render this configuration's node styles as
    /// named PlantUML stereotypes (see [`crate::rdf_core::visualizer::VisualRDFNode`]'s stereotypes).
    pub fn style_sheet(&self) -> StyleSheet {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(node_style_rule("reifier", &self.reifier_style));
        sheet.add_rule(node_style_rule("literal", &self.literal_style));
        sheet.add_rule(node_style_rule("uri", &self.uri_style));
        sheet.add_rule(node_style_rule("bnode", &self.bnode_style));
        sheet.add_rule(node_style_rule("asserted", &self.asserted_style));
        sheet.add_rule(node_style_rule("non_asserted", &self.non_asserted_style));
        sheet.add_rule(node_style_rule(
            "asserted_triple_term",
            &self.asserted_triple_term_style,
        ));
        sheet.add_rule(node_style_rule(
            "non_asserted_triple_term",
            &self.non_asserted_triple_term_style,
        ));
        sheet.add_rule(node_style_rule("named_graph", &self.named_graph_style));
        sheet.add_rule(node_style_rule("graph_name", &self.graph_name_style));
        sheet
    }
}

fn node_style_rule(name: &str, style: &NodeStyle) -> StyleRule {
    StyleRule::new(name)
        .with_background_color(style.background_color())
        .with_line_color(style.line_color())
        .with_line_thickness(style.line_thickness())
        .with_round_corner(style.round_corner())
        .with_line_style(style.line_style())
}

impl Default for RDFVisualizationConfig {
    fn default() -> Self {
        Self::new()
    }
}

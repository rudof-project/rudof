//! Renders a [`Diagram`] to [Graphviz](https://graphviz.org) DOT syntax, and (off `wasm`) to an
//! image by shelling out to the `dot` command.

use crate::backends::markup::{spans, strip_links};
use crate::config::{EdgeShape, Layout, VizConfig};
use crate::model::{
    BoxId, Connector, ConnectorKind, Diagram, DiagramBox, Direction, LineType, Nesting, Shape, TripleOutline,
    TripleParts,
};
use crate::render::{DiagramRenderer, RenderError};
use crate::style::{Color, LineStyle, StyleRule, StyleSheet};
use std::io::Write;

#[cfg(not(target_family = "wasm"))]
use {
    crate::render::{ExternalToolRenderer, ImageFormat},
    std::path::Path,
    std::process::Command,
};

/// Renders a [`Diagram`] to Graphviz DOT text (and, off `wasm`, to an image via `dot`).
#[derive(Debug, Clone)]
pub struct GraphVizBackend {
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    dot_path: std::path::PathBuf,
    config: VizConfig,
}

impl GraphVizBackend {
    /// Creates a backend that will invoke `dot_path` (e.g. `"dot"`, resolved via `PATH`, or an
    /// absolute path) when asked to render an image. Ignored for text-only rendering.
    pub fn new(dot_path: impl Into<std::path::PathBuf>) -> Self {
        GraphVizBackend {
            dot_path: dot_path.into(),
            config: VizConfig::default(),
        }
    }

    /// Sets the layout, the shape of the edges, the direction and the spacing of the diagrams.
    #[must_use]
    pub fn with_config(mut self, config: VizConfig) -> Self {
        self.config = config;
        self
    }

    /// The value of the `splines` attribute, from the config or else from the diagram.
    fn splines(&self, diagram: &Diagram) -> Option<&'static str> {
        match self.config.edges {
            Some(EdgeShape::Straight) => Some("line"),
            Some(EdgeShape::Curved) => Some("curved"),
            Some(EdgeShape::Spline) => Some("spline"),
            Some(EdgeShape::Polyline) => Some("polyline"),
            Some(EdgeShape::Orthogonal) => Some("ortho"),
            None => match diagram.line_type() {
                LineType::Orthogonal => Some("ortho"),
                LineType::Polyline => Some("polyline"),
                LineType::Default => None,
            },
        }
    }
}

impl Default for GraphVizBackend {
    fn default() -> Self {
        GraphVizBackend::new("dot")
    }
}

impl DiagramRenderer for GraphVizBackend {
    fn render<W: Write>(&self, diagram: &Diagram, writer: &mut W) -> Result<(), RenderError> {
        writeln!(writer, "digraph diagram {{")?;
        // `dot` runs another layout program when the graph sets `layout`.
        if let Some(engine) = self.config.layout.graphviz_engine().filter(|e| *e != "dot") {
            writeln!(writer, "  layout={engine};")?;
        }
        let direction = self.config.direction.or(diagram.direction());
        match direction {
            Some(Direction::LeftToRight) => writeln!(writer, "  rankdir=LR;")?,
            Some(Direction::TopToBottom) => writeln!(writer, "  rankdir=TB;")?,
            None => {},
        }
        let splines = self.splines(diagram);
        if let Some(splines) = splines {
            writeln!(writer, "  splines={splines};")?;
        }
        // Orthogonal routing ignores normal edge labels, but places external labels.
        let orthogonal = splines == Some("ortho");
        if orthogonal {
            writeln!(writer, "  forcelabels=true;")?;
        }
        if let Some(spacing) = self.config.spacing {
            writeln!(writer, "  nodesep={};", inches(spacing as f64))?;
            writeln!(writer, "  ranksep={};", inches(spacing as f64 * 1.5))?;
        }
        writeln!(writer, "  node [fontname=\"Helvetica\", fontsize=10];")?;
        writeln!(writer, "  edge [fontname=\"Helvetica\", fontsize=9];")?;
        if let Some(skin) = diagram.class_skin() {
            writeln!(writer, "  edge [color=\"{}\"];", skin.arrow_color.name())?;
        }

        // Edges to a triple or group box end at the border of its cluster.
        if diagram.boxes().any(DiagramBox::is_container) {
            writeln!(writer, "  compound=true;")?;
        }
        let ctx = Context {
            diagram,
            nesting: diagram.nesting(),
            // In a left to right layout, `dot` already puts the subject and the object side by side.
            side_by_side: direction != Some(Direction::LeftToRight),
            // With small boxes, the orthogonal edges of `twopi` crash more often in Graphviz 2.43.
            tight: !(orthogonal && self.config.layout == Layout::Radial),
        };
        for b in diagram.top_level_boxes(&ctx.nesting) {
            write_box(writer, &ctx, b, "  ")?;
        }
        // A flat triple box sits between its subject and its object.
        for b in diagram.boxes().filter(|b| ctx.nesting.is_flat(b.id())) {
            if let Some(parts) = b.triple_parts() {
                let dashed = || "style=\"dashed\"".to_owned();
                write_edge(
                    writer,
                    &ctx,
                    "  ",
                    parts.subject(),
                    b.id(),
                    vec![dashed(), "arrowhead=none".to_owned()],
                )?;
                write_edge(writer, &ctx, "  ", b.id(), parts.object(), vec![dashed()])?;
            }
        }
        for c in diagram.connectors() {
            write_connector(writer, &ctx, c, orthogonal)?;
        }

        writeln!(writer, "}}")?;
        Ok(())
    }
}

struct Context<'a> {
    diagram: &'a Diagram,
    nesting: Nesting,
    side_by_side: bool,
    /// The tables have no space around them, so the edges touch the boxes.
    tight: bool,
}

impl Context<'_> {
    /// Whether a triple box is one node: it is flat, and it has no boxes on its border.
    fn is_plain_node(&self, id: BoxId) -> bool {
        self.nesting.is_flat(id) && self.diagram.attached_boxes(id).next().is_none()
    }

    /// The nodes of the content of the cluster of the box `id`, at any depth.
    fn nodes_inside(&self, id: BoxId) -> Vec<BoxId> {
        if self.nesting.is_flat(id) {
            return vec![id];
        }
        let mut nodes = Vec::new();
        let mut pending = self.held_by(id);
        while let Some(part) = pending.pop() {
            if self.diagram.get_box(part).is_some_and(|b| !b.is_container()) || self.is_plain_node(part) {
                nodes.push(part);
                continue;
            }
            nodes.extend(self.diagram.attached_boxes(part).map(DiagramBox::id));
            if self.nesting.is_flat(part) {
                nodes.push(part);
            }
            pending.extend(self.held_by(part));
        }
        nodes
    }

    /// The boxes directly inside the box `id`, the last one first.
    fn held_by(&self, id: BoxId) -> Vec<BoxId> {
        let held = self.diagram.held_boxes(&self.nesting, id).into_iter().rev();
        held.map(DiagramBox::id).collect()
    }
}

/// The spans of a text as the content of a cell.
fn html_text(text: &str) -> String {
    let spans = spans(text).0.into_iter().map(|span| {
        let text = escape_html(&span.text).replace('\n', "<BR/>");
        match span.color {
            Some(color) => format!("<FONT COLOR=\"{}\">{text}</FONT>", escape_html(&color)),
            None => text,
        }
    });
    spans.collect()
}

fn style_rule_for<'a>(b: &DiagramBox, sheet: &'a StyleSheet) -> Option<&'a StyleRule> {
    let stereotype = b.stereotype()?;
    sheet.rules().find(|r| r.name() == stereotype)
}

fn write_box<W: Write>(writer: &mut W, ctx: &Context, b: &DiagramBox, indent: &str) -> Result<(), RenderError> {
    let diagram = ctx.diagram;
    let style_sheet = diagram.style_sheet();
    let class_skin = diagram.class_skin();
    let id = escape_dot(&b.id().to_string());
    match b.shape() {
        Shape::Class | Shape::Untitled => {
            // The rule of its stereotype, then the class skin of the diagram
            let rule = style_rule_for(b, style_sheet);
            let border_color = rule
                .and_then(StyleRule::line_color)
                .map(|c| c.name())
                .or(class_skin.map(|s| s.border_color.name()))
                .unwrap_or("black".into());
            let background_color = rule
                .and_then(StyleRule::background_color)
                .map(|c| c.name())
                .or(class_skin.map(|s| s.background_color.name()))
                .unwrap_or("white".into());
            let href_attr = b
                .href()
                .map(|h| format!(" HREF=\"{}\"", escape_html(h)))
                .unwrap_or_default();
            let mut label = format!(
                "<TABLE BORDER=\"1\" CELLBORDER=\"1\" CELLSPACING=\"0\" COLOR=\"{border_color}\" BGCOLOR=\"{background_color}\"{href_attr}>"
            );
            if b.shape() == Shape::Class {
                label.push_str(&format!("<TR><TD><B>{}</B></TD></TR>", html_text(b.title())));
            } else if b.compartments().is_empty() {
                label.push_str("<TR><TD> </TD></TR>");
            }
            for line in b.compartments() {
                // A compartment of several lines is one cell, with its lines aligned to the left
                let text = html_text(line);
                if line.contains('\n') {
                    label.push_str(&format!("<TR><TD ALIGN=\"LEFT\" BALIGN=\"LEFT\">{text}</TD></TR>"));
                } else {
                    label.push_str(&format!("<TR><TD ALIGN=\"LEFT\">{text}</TD></TR>"));
                }
            }
            label.push_str("</TABLE>");
            let size = if ctx.tight { "margin=0, width=0, height=0, " } else { "" };
            writeln!(writer, "{indent}\"{id}\" [shape=plaintext, {size}label=<{label}>];")?;
        },
        Shape::Rectangle
        | Shape::Cloud
        | Shape::Hexagon
        | Shape::Barrel
        | Shape::Ellipse
        | Shape::RoundedRectangle
        | Shape::Text => {
            let (text, text_href) = strip_links(b.title());
            let href = b.href().or(text_href.as_deref());
            write_node(
                writer,
                indent,
                b,
                shape_keyword(b.shape()),
                &text,
                href,
                style_rule_for(b, style_sheet),
            )?;
        },
        Shape::Triple if ctx.is_plain_node(b.id()) => {
            let Some(parts) = b.triple_parts() else {
                return Ok(());
            };
            let shape_keyword = match parts.outline() {
                TripleOutline::Cloud => "ellipse",
                TripleOutline::Rectangle => "box",
            };
            let (text, text_href) = strip_links(parts.predicate());
            let href = parts.predicate_href().or(text_href.as_deref());
            write_node(
                writer,
                indent,
                b,
                shape_keyword,
                &text,
                href,
                style_rule_for(b, style_sheet),
            )?;
        },
        Shape::Triple | Shape::Group => write_cluster(writer, ctx, b, indent)?,
    }
    Ok(())
}

/// Writes a triple box as a cluster around its subject and its object, or around its predicate if it
/// is flat. Writes a group as a cluster around its members. The boxes on its border are the last nodes of the cluster.
fn write_cluster<W: Write>(writer: &mut W, ctx: &Context, b: &DiagramBox, indent: &str) -> Result<(), RenderError> {
    let diagram = ctx.diagram;
    writeln!(writer, "{indent}subgraph \"{}\" {{", cluster_name(b.id()))?;
    let outer = format!("{indent}  ");
    writeln!(writer, "{outer}label=\"\";")?;
    write_cluster_style(
        writer,
        b.outline().unwrap_or_default(),
        style_rule_for(b, diagram.style_sheet()),
        &outer,
    )?;

    let attached: Vec<_> = diagram.attached_boxes(b.id()).collect();
    let mut inner = outer.clone();
    if !attached.is_empty() {
        // Graphviz cannot put a node on the border of a cluster. The space goes around an invisible
        // cluster with the content, so the attached boxes touch the border from the inside.
        writeln!(writer, "{outer}margin=0;")?;
        writeln!(writer, "{outer}subgraph \"{}_content\" {{", cluster_name(b.id()))?;
        inner.push_str("  ");
        writeln!(writer, "{inner}style=\"\"; peripheries=0; margin=12;")?;
    }
    if let Some(parts) = b.triple_parts() {
        write_triple_content(writer, ctx, b, parts, &inner)?;
    }
    if b.group_parts().is_some() {
        for member in diagram.held_boxes(&ctx.nesting, b.id()) {
            write_box(writer, ctx, member, &inner)?;
        }
    }
    if !attached.is_empty() {
        writeln!(writer, "{outer}}}")?;
        let content = ctx.nodes_inside(b.id());
        for (i, a) in attached.iter().enumerate() {
            write_attached(writer, a, style_rule_for(a, diagram.style_sheet()), &outer)?;
            // Invisible edges put the attached boxes after the content, below different nodes. A
            // content with more than two nodes can have several rows, so they go after all of them.
            let below_all = content.len() > 2;
            for (j, node) in content.iter().enumerate() {
                if !below_all && j != i % content.len() {
                    continue;
                }
                // A group can have many nodes, so these edges must not pull them together
                let weight = if b.group_parts().is_some() { ", weight=0" } else { "" };
                writeln!(writer, "{outer}\"{node}\" -> \"{}\" [style=\"invis\"{weight}];", a.id())?;
            }
        }
    }
    writeln!(writer, "{indent}}}")?;
    Ok(())
}

/// Writes the subject, the object and the predicate of a triple box, or only its predicate if it is flat.
fn write_triple_content<W: Write>(
    writer: &mut W,
    ctx: &Context,
    b: &DiagramBox,
    parts: &TripleParts,
    indent: &str,
) -> Result<(), RenderError> {
    let diagram = ctx.diagram;
    let (text, text_href) = strip_links(parts.predicate());
    let href = parts.predicate_href().or(text_href.as_deref());
    if ctx.nesting.is_flat(b.id()) {
        let link = href.map(|h| format!(", URL=\"{}\"", escape_dot(h))).unwrap_or_default();
        writeln!(
            writer,
            "{indent}\"{}\" [shape=plaintext, margin=0, width=0, height=0, label=\"{}\"{link}];",
            b.id(),
            escape_dot(&text)
        )?;
    } else {
        for part in [parts.subject(), parts.object()] {
            if let Some(part_box) = diagram.get_box(part) {
                write_box(writer, ctx, part_box, indent)?;
            }
        }
        let mut attrs = vec![format!("label=\"{}\"", escape_dot(&text))];
        if let Some(href) = href {
            attrs.push(format!("URL=\"{}\"", escape_dot(href)));
        }
        write_edge(writer, ctx, indent, parts.subject(), parts.object(), attrs)?;
        // Puts a plain subject and object side by side, as in `subject -> object`.
        let is_plain = |id| diagram.get_box(id).is_some_and(|p| !p.is_container());
        if ctx.side_by_side && is_plain(parts.subject()) && is_plain(parts.object()) {
            writeln!(
                writer,
                "{indent}{{ rank=same; \"{}\"; \"{}\"; }}",
                parts.subject(),
                parts.object()
            )?;
        }
    }
    Ok(())
}

fn write_cluster_style<W: Write>(
    writer: &mut W,
    outline: TripleOutline,
    rule: Option<&StyleRule>,
    inner: &str,
) -> Result<(), RenderError> {
    // Clusters cannot have the shape of a cloud, so a cloud gets rounded corners.
    let mut styles = Vec::new();
    let round_corner = rule.and_then(StyleRule::round_corner).is_some_and(|r| r > 0);
    if outline == TripleOutline::Cloud || round_corner {
        styles.push("rounded");
    }
    if rule.and_then(StyleRule::background_color).is_some() {
        styles.push("filled");
    }
    styles.extend(rule.and_then(|r| r.line_style()).and_then(line_style_to_dot));
    if !styles.is_empty() {
        writeln!(writer, "{inner}style=\"{}\";", styles.join(","))?;
    }
    if let Some(rule) = rule {
        if let Some(bg) = rule.background_color() {
            writeln!(writer, "{inner}fillcolor=\"{}\";", bg.name())?;
        }
        if let Some(lc) = rule.line_color() {
            writeln!(writer, "{inner}color=\"{}\";", lc.name())?;
        }
        if let Some(t) = rule.line_thickness() {
            writeln!(writer, "{inner}penwidth={};", (t as f64).max(1.0))?;
        }
    }
    Ok(())
}

/// Writes a small box for the border of a triple box.
fn write_attached<W: Write>(
    writer: &mut W,
    b: &DiagramBox,
    rule: Option<&StyleRule>,
    indent: &str,
) -> Result<(), RenderError> {
    let (text, text_href) = strip_links(b.title());
    let (text, href) = (text.trim(), b.href().or(text_href.as_deref()));
    let size = if text.is_empty() {
        "fixedsize=true, width=0.35, height=0.2"
    } else {
        "margin=\"0.03,0.01\", width=0, height=0"
    };
    let background = rule.and_then(StyleRule::background_color);
    let rule = rule.cloned().unwrap_or_else(|| StyleRule::new(""));
    let text_color = rule.text_color().or(background.map(Color::contrast));
    let rule = match text_color {
        Some(color) => rule.with_text_color(color),
        None => rule,
    };
    write_node(
        writer,
        indent,
        b,
        &format!("{}, {size}", shape_keyword(b.shape())),
        text,
        href,
        Some(&rule),
    )
}

/// Writes a plain node with the colors and the line style of its style rule.
fn write_node<W: Write>(
    writer: &mut W,
    indent: &str,
    b: &DiagramBox,
    shape_keyword: &str,
    text: &str,
    href: Option<&str>,
    rule: Option<&StyleRule>,
) -> Result<(), RenderError> {
    let id = escape_dot(&b.id().to_string());
    let mut styles = vec!["filled"];
    match b.shape() {
        Shape::Text => styles = vec!["solid"],
        Shape::RoundedRectangle | Shape::Barrel => styles.insert(0, "rounded"),
        _ => {},
    }
    styles.extend(rule.and_then(|r| r.line_style()).and_then(line_style_to_dot));
    let mut attrs = vec![
        format!("shape={shape_keyword}"),
        format!("style=\"{}\"", styles.join(",")),
        format!("label=\"{}\"", escape_dot(text)),
    ];
    // Graphviz has no barrel. A higher box with round corners looks similar
    if b.shape() == Shape::Barrel {
        attrs.push("width=0.6, height=0.6".to_owned());
    }
    if let Some(href) = href {
        attrs.push(format!("URL=\"{}\"", escape_dot(href)));
    }
    if let Some(rule) = rule {
        if let Some(text_color) = rule.text_color() {
            attrs.push(format!("fontcolor=\"{}\"", text_color.name()));
        }
        if let Some(bg) = rule.background_color() {
            attrs.push(format!("fillcolor=\"{}\"", bg.name()));
        }
        if let Some(lc) = rule.line_color() {
            attrs.push(format!("color=\"{}\"", lc.name()));
        }
        if let Some(t) = rule.line_thickness() {
            attrs.push(format!("penwidth={}", (t as f64).max(1.0)));
        }
    }
    writeln!(writer, "{indent}\"{id}\" [{}];", attrs.join(", "))?;
    Ok(())
}

/// The Graphviz shape of a plain box.
///
/// `shape=cloud` isn't a portable choice: it's absent from the classic Graphviz shape catalog (as of
/// at least 2.43, `dot` silently falls back to a plain box and prints a warning), so `Shape::Cloud`
/// uses `ellipse` instead — the closest native, warning-free shape to PlantUML's literal cloud
/// bubble, and still visually distinct from the flat `box` used for `Shape::Rectangle`.
fn shape_keyword(shape: Shape) -> &'static str {
    match shape {
        Shape::Cloud | Shape::Ellipse => "ellipse",
        Shape::Hexagon => "hexagon",
        Shape::Text => "plaintext",
        _ => "box",
    }
}

fn cluster_name(id: BoxId) -> String {
    format!("cluster_{id}")
}

/// The node that an edge to box `id` attaches to: the box itself, or for a cluster, the
/// first node inside it. The second value is the cluster.
fn edge_end(ctx: &Context, id: BoxId) -> (BoxId, Option<String>) {
    let mut node = id;
    // Nesting has no cycles, but the bound keeps a malformed diagram from looping forever.
    for _ in 0..=ctx.diagram.boxes().count() {
        if ctx.nesting.is_flat(node) {
            break;
        }
        match ctx.diagram.held_boxes(&ctx.nesting, node).first() {
            Some(first) => node = first.id(),
            None => break,
        }
    }
    let is_flat_cluster = ctx.nesting.is_flat(id) && !ctx.is_plain_node(id);
    let cluster = (node != id || is_flat_cluster).then(|| cluster_name(id));
    (node, cluster)
}

/// Writes an edge from `source` to `target`, with `attrs` and the cluster attributes it needs.
fn write_edge<W: Write>(
    writer: &mut W,
    ctx: &Context,
    indent: &str,
    source: BoxId,
    target: BoxId,
    mut attrs: Vec<String>,
) -> Result<(), RenderError> {
    let (source, tail_cluster) = edge_end(ctx, source);
    let (target, head_cluster) = edge_end(ctx, target);
    if let Some(cluster) = tail_cluster {
        attrs.push(format!("ltail=\"{cluster}\""));
    }
    if let Some(cluster) = head_cluster {
        attrs.push(format!("lhead=\"{cluster}\""));
    }
    let attr_str = if attrs.is_empty() {
        String::new()
    } else {
        format!(" [{}]", attrs.join(", "))
    };
    let source = escape_dot(&source.to_string());
    let target = escape_dot(&target.to_string());
    writeln!(writer, "{indent}\"{source}\" -> \"{target}\"{attr_str};")?;
    Ok(())
}

/// `pixels` in inches, the unit of Graphviz, with at most three decimals.
fn inches(pixels: f64) -> f64 {
    (pixels / 72.0 * 1000.0).round() / 1000.0
}

/// Writes one edge. With `external_labels`, the label is an `xlabel`.
fn write_connector<W: Write>(
    writer: &mut W,
    ctx: &Context,
    c: &Connector,
    external_labels: bool,
) -> Result<(), RenderError> {
    let mut attrs = Vec::new();
    match c.kind() {
        ConnectorKind::Generalization => {
            attrs.push("arrowhead=empty".to_owned());
        },
        ConnectorKind::Association | ConnectorKind::Line => {
            if c.kind() == ConnectorKind::Line {
                attrs.push("arrowhead=none".to_owned());
            }
            let (text, text_href) = strip_links(c.label().unwrap_or(""));
            if !text.is_empty() {
                let name = if external_labels { "xlabel" } else { "label" };
                attrs.push(format!("{name}=\"{}\"", escape_dot(&text)));
            }
            if let Some(decoration) = c.target_decoration() {
                let (dtext, _) = strip_links(decoration);
                let dtext = dtext.trim();
                if !dtext.is_empty() {
                    attrs.push(format!("headlabel=\"{}\"", escape_dot(dtext)));
                }
            }
            if let Some(style) = c.style() {
                attrs.push(format!("color=\"{}\"", style.line_color().name()));
                attrs.push(format!("fontcolor=\"{}\"", style.text_color().name()));
                if let Some(dot_style) = line_style_to_dot(style.line_thickness()) {
                    attrs.push(format!("style=\"{dot_style}\""));
                }
            }
            if let Some(href) = c.href().or(text_href.as_deref()) {
                attrs.push(format!("URL=\"{}\"", escape_dot(href)));
            }
        },
    }
    write_edge(writer, ctx, "  ", c.source(), c.target(), attrs)
}

fn line_style_to_dot(style: LineStyle) -> Option<&'static str> {
    match style {
        LineStyle::Bold => Some("bold"),
        LineStyle::Normal => None,
        LineStyle::Dashed => Some("dashed"),
        LineStyle::Dotted => Some("dotted"),
    }
}

fn escape_dot(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(not(target_family = "wasm"))]
impl ExternalToolRenderer for GraphVizBackend {
    fn build_command(&self, source_file: &Path, out_dir: &Path, format: ImageFormat) -> Result<Command, RenderError> {
        let out_param = match format {
            ImageFormat::Png => "-Tpng",
            ImageFormat::Svg => "-Tsvg",
        };
        let mut command = Command::new(&self.dot_path);
        command
            .arg(out_param)
            .arg(source_file)
            .arg("-o")
            .arg(out_dir.join(self.output_file_name(format)));
        Ok(command)
    }

    fn output_file_name(&self, format: ImageFormat) -> &'static str {
        match format {
            ImageFormat::Png => "diagram.png",
            ImageFormat::Svg => "diagram.svg",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::fixtures::{
        attached_diagram, attached_to_flat_diagram, group_diagram, nested_triple_diagram, shared_subject_diagram,
    };
    use crate::model::{BoxId, ClassSkin, Diagram, DiagramBox, Shape};
    use crate::style::{ArrowStyle, Color, LineStyle, StyleRule, StyleSheet};

    fn render_with(config: VizConfig, diagram: &Diagram) -> String {
        let mut out = Vec::new();
        GraphVizBackend::default()
            .with_config(config)
            .render(diagram, &mut out)
            .unwrap();
        String::from_utf8(out).unwrap()
    }

    fn two_boxes() -> Diagram {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, ":A"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":B"));
        diagram.add_connector(
            crate::model::Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association).with_label(":p"),
        );
        diagram
    }

    #[test]
    fn the_default_config_changes_nothing() {
        let diagram = two_boxes().with_direction(Direction::TopToBottom);
        assert_eq!(render_with(VizConfig::default(), &diagram), render_to_string(&diagram));
    }

    #[test]
    fn the_config_selects_the_graphviz_layout() {
        for (layout, expected) in [
            (Layout::Force, None),
            (Layout::Layered, None),
            (Layout::Circular, Some("layout=circo;")),
            (Layout::Radial, Some("layout=twopi;")),
        ] {
            let config = VizConfig {
                layout,
                ..VizConfig::default()
            };
            let text = render_with(config, &two_boxes());
            match expected {
                Some(line) => assert!(text.contains(line), "{layout}: {text}"),
                None => assert!(!text.contains("layout="), "{layout}: {text}"),
            }
        }
    }

    #[test]
    fn the_config_sets_the_shape_of_the_edges() {
        for (edges, splines) in [
            (EdgeShape::Straight, "line"),
            (EdgeShape::Curved, "curved"),
            (EdgeShape::Spline, "spline"),
            (EdgeShape::Polyline, "polyline"),
            (EdgeShape::Orthogonal, "ortho"),
        ] {
            let config = VizConfig {
                edges: Some(edges),
                ..VizConfig::default()
            };
            // The config wins over the line type of the diagram.
            let text = render_with(config, &two_boxes().with_line_type(LineType::Polyline));
            assert!(text.contains(&format!("splines={splines};")), "{edges}: {text}");
        }
    }

    #[test]
    fn orthogonal_edges_use_external_labels() {
        // Graphviz ignores normal labels on orthogonal edges, and prints a warning.
        let text = render_with(VizConfig::default(), &two_boxes().with_line_type(LineType::Orthogonal));
        assert!(text.contains("forcelabels=true;"), "{text}");
        assert!(text.contains("xlabel=\":p\""), "{text}");
        assert!(!text.contains(" label=\":p\""), "{text}");
    }

    #[test]
    fn the_config_sets_the_direction_and_the_spacing() {
        let config = VizConfig {
            direction: Some(Direction::LeftToRight),
            spacing: Some(36),
            ..VizConfig::default()
        };
        let text = render_with(config, &two_boxes().with_direction(Direction::TopToBottom));
        assert!(text.contains("rankdir=LR;"), "{text}");
        assert!(!text.contains("rankdir=TB;"), "{text}");
        assert!(text.contains("nodesep=0.5;"), "{text}");
        assert!(text.contains("ranksep=0.75;"), "{text}");
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_real_dot_binary_accepts_every_layout_and_edge_shape() {
        if Command::new("dot").arg("-V").output().is_err() {
            eprintln!("skipping: `dot` is not installed in this environment");
            return;
        }
        for layout in [Layout::Force, Layout::Layered, Layout::Circular, Layout::Radial] {
            // Some Graphviz packages only install the `dot` layout plugin.
            let program = layout.graphviz_engine().unwrap_or("dot");
            if program != "dot" && !dot_can_run(program) {
                eprintln!("skipping {layout}: this `dot` has no `{program}` layout plugin");
                continue;
            }
            for edges in [
                EdgeShape::Straight,
                EdgeShape::Curved,
                EdgeShape::Spline,
                EdgeShape::Polyline,
                EdgeShape::Orthogonal,
            ] {
                let config = VizConfig {
                    layout,
                    edges: Some(edges),
                    direction: Some(Direction::LeftToRight),
                    spacing: Some(30),
                    ..VizConfig::default()
                };
                let mut out = Vec::new();
                GraphVizBackend::default()
                    .with_config(config)
                    .render_image(&two_boxes(), ImageFormat::Svg, &mut out)
                    .unwrap_or_else(|e| panic!("{layout} {edges}: {e}"));
                assert!(String::from_utf8(out).unwrap().contains("<svg"), "{layout} {edges}");
            }
        }
    }

    /// Whether the local `dot` can run the layout program `program`.
    #[cfg(not(target_family = "wasm"))]
    fn dot_can_run(program: &str) -> bool {
        use std::io::Write as _;
        use std::process::Stdio;
        let Ok(mut child) = Command::new("dot")
            .args([format!("-K{program}"), "-Tsvg".to_owned()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let written = child
            .stdin
            .take()
            .is_some_and(|mut stdin| stdin.write_all(b"digraph { a -> b }").is_ok());
        child.wait().is_ok_and(|status| status.success()) && written
    }

    fn render_to_string(diagram: &Diagram) -> String {
        let backend = GraphVizBackend::default();
        let mut out = Vec::new();
        backend.render(diagram, &mut out).expect("render should succeed");
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn wraps_output_in_digraph() {
        let text = render_to_string(&Diagram::new());
        assert!(text.starts_with("digraph diagram {"));
        assert!(text.trim_end().ends_with('}'));
    }

    #[test]
    fn renders_a_rectangle_node_with_stripped_link_and_style_sheet_colors() {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(
            StyleRule::new("uri")
                .with_background_color(Color::White)
                .with_line_color(Color::Blue)
                .with_line_thickness(1),
        );
        let mut diagram = Diagram::new().with_style_sheet(sheet);
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Rectangle, "ex:Alice")
                .with_href("http://example.org/Alice")
                .with_stereotype("uri"),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("shape=box"));
        assert!(text.contains("label=\"ex:Alice\""));
        assert!(text.contains("URL=\"http://example.org/Alice\""));
        assert!(text.contains("fillcolor=\"White\""));
        assert!(text.contains("color=\"Blue\""));
    }

    #[test]
    fn renders_a_cloud_node_as_an_ellipse_not_a_boxed_shape() {
        // Regression test: `shape=cloud` isn't in the portable Graphviz shape catalog, so this
        // must not silently fall back to a plain/rounded box (indistinguishable from
        // `Shape::Rectangle`) the way `dot` itself would.
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Cloud, " ").with_stereotype("non_asserted"));

        let text = render_to_string(&diagram);
        assert!(text.contains("shape=ellipse"));
        assert!(!text.contains("shape=box"));
        assert!(!text.contains("shape=cloud"));
    }

    #[test]
    fn renders_a_triple_box_as_a_cluster_with_its_subject_and_object() {
        let text = render_to_string(&nested_triple_diagram());
        assert!(text.contains("compound=true;"), "{text}");
        assert!(text.contains("subgraph \"cluster_5\" {"), "{text}");
        assert!(text.contains("subgraph \"cluster_4\" {"), "{text}");
        // The cloud outline has rounded corners, and the style sheet makes it dashed.
        assert!(text.contains("style=\"rounded,dashed\";"), "{text}");
        assert!(text.contains("\"2\" -> \"3\" [label=\":age\"];"), "{text}");
        assert!(text.contains("{ rank=same; \"2\"; \"3\"; }"), "{text}");
        assert!(!text.contains("rank=same; \"1\""), "{text}");
        // An edge to a nested triple ends at the border of its cluster.
        assert!(
            text.contains("\"1\" -> \"2\" [label=\":knows\", URL=\"http://example.org/knows\", lhead=\"cluster_4\"];"),
            "{text}"
        );
        assert!(
            text.contains("\"0\" -> \"1\" [label=\"reifies\", lhead=\"cluster_5\"];"),
            "{text}"
        );
        // Every box is declared once, inside its cluster.
        assert_eq!(text.matches("\"2\" [shape").count(), 1, "{text}");
        assert_eq!(text.matches("\"5\" [shape").count(), 0, "{text}");
    }

    #[test]
    fn a_triple_box_with_round_corners_is_a_rounded_cluster() {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(
            StyleRule::new("t")
                .with_round_corner(10)
                .with_background_color(Color::LightBlue),
        );
        let mut diagram = Diagram::new().with_style_sheet(sheet);
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "B"));
        diagram.add_box(
            DiagramBox::triple(
                BoxId::new(2),
                crate::model::TripleParts::new(BoxId::new(0), "p", BoxId::new(1)),
            )
            .with_stereotype("t"),
        );
        let text = render_to_string(&diagram);
        assert!(text.contains("style=\"rounded,filled\";"), "{text}");
        assert!(text.contains("fillcolor=\"LightBlue\";"), "{text}");
    }

    #[test]
    fn a_left_to_right_triple_box_does_not_need_rank_same() {
        let config = VizConfig {
            direction: Some(Direction::LeftToRight),
            ..VizConfig::default()
        };
        let text = render_with(config, &nested_triple_diagram());
        assert!(!text.contains("rank=same"), "{text}");
    }

    #[test]
    fn a_shared_box_is_written_once_and_the_second_triple_box_is_flat() {
        let text = render_to_string(&shared_subject_diagram());
        assert_eq!(text.matches("\"0\" [shape").count(), 1, "{text}");
        assert!(text.contains("subgraph \"cluster_3\""), "{text}");
        assert!(!text.contains("cluster_4"), "{text}");
        assert!(
            text.contains(
                "\"4\" [shape=ellipse, style=\"filled,dashed\", label=\":award\", URL=\"http://example.org/award\""
            ),
            "{text}"
        );
        assert!(
            text.contains("\"0\" -> \"4\" [style=\"dashed\", arrowhead=none];"),
            "{text}"
        );
        assert!(text.contains("\"4\" -> \"2\" [style=\"dashed\"];"), "{text}");
        assert!(text.contains("\"5\" -> \"4\" [label=\"reifies\"];"), "{text}");
    }

    #[test]
    fn renders_the_line_style_of_a_box() {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(StyleRule::new("dotted").with_line_style(LineStyle::Dotted));
        let mut diagram = Diagram::new().with_style_sheet(sheet);
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A").with_stereotype("dotted"));
        let text = render_to_string(&diagram);
        assert!(text.contains("style=\"filled,dotted\""), "{text}");
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_real_dot_binary_accepts_triple_boxes() {
        if !dot_can_run("dot") {
            return;
        }
        for diagram in [nested_triple_diagram(), shared_subject_diagram()] {
            let mut out = Vec::new();
            GraphVizBackend::default()
                .render_image(&diagram, ImageFormat::Svg, &mut out)
                .expect("dot accepts triple boxes");
            assert!(String::from_utf8(out).unwrap().contains("<svg"));
        }
    }

    #[test]
    fn renders_a_class_box_as_an_html_table_with_compartments() {
        let mut diagram = Diagram::new().with_class_skin(ClassSkin {
            border_color: Color::Black,
            background_color: Color::LightBlue,
            arrow_color: Color::Black,
        });
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Class, ":Person")
                .with_compartments(vec!["[[http://schema.org/name schema:name]] : xsd:string".to_owned()]),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("shape=plaintext"));
        assert!(text.contains("<TABLE"));
        assert!(text.contains("BGCOLOR=\"LightBlue\""));
        assert!(text.contains("<B>:Person</B>"));
        assert!(text.contains("schema:name : xsd:string"));
        assert!(!text.contains("[["));
    }

    #[test]
    fn renders_a_generalization_arrow() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, ":Employee"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":Person"));
        diagram.add_connector(Connector::new(
            BoxId::new(0),
            BoxId::new(1),
            ConnectorKind::Generalization,
        ));

        let text = render_to_string(&diagram);
        assert!(text.contains("\"0\" -> \"1\" [arrowhead=empty];"));
    }

    #[test]
    fn renders_an_association_with_cardinality_and_arrow_style() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, ":Person"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":Company"));
        diagram.add_connector(
            Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association)
                .with_label(":worksFor")
                .with_target_decoration("*"),
        );
        diagram.add_connector(
            Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association)
                .with_label("subj")
                .with_style(ArrowStyle::new().with_line_color(Color::Blue)),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("label=\":worksFor\""));
        assert!(text.contains("headlabel=\"*\""));
        assert!(text.contains("label=\"subj\""));
        assert!(text.contains("color=\"Blue\""));
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn render_image_produces_a_valid_svg_via_the_real_dot_binary() {
        // `dot` isn't guaranteed to be installed everywhere this test suite runs (e.g. it isn't
        // on the plain `ubuntu-latest` GitHub Actions runner this crate's CI uses, mirroring
        // how the PlantUML backend has no equivalent "real java -jar" test either) — skip rather
        // than fail when it's simply not present, but still fail loudly on any other error.
        if Command::new("dot").arg("-V").output().is_err() {
            eprintln!("skipping: `dot` is not installed in this environment");
            return;
        }

        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "B"));
        diagram.add_connector(Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association));

        let backend = GraphVizBackend::default();
        let mut out = Vec::new();
        backend
            .render_image(&diagram, ImageFormat::Svg, &mut out)
            .expect("dot is installed (checked above), so rendering should succeed");

        let svg = String::from_utf8(out).unwrap();
        assert!(svg.contains("<svg"), "expected SVG output, got: {svg}");
    }

    fn class_rule_diagram() -> Diagram {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(
            StyleRule::new("pg_node")
                .with_background_color(Color::LightBlue)
                .with_line_color(Color::Blue),
        );
        Diagram::new().with_style_sheet(sheet)
    }

    #[test]
    fn a_class_box_takes_the_colours_of_the_rule_of_its_stereotype() {
        let mut diagram = class_rule_diagram();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, "n1 : Person").with_stereotype("pg_node"));
        let text = render_to_string(&diagram);
        assert!(text.contains("COLOR=\"Blue\" BGCOLOR=\"LightBlue\""), "{text}");
    }

    #[test]
    fn a_line_break_in_a_compartment_is_a_new_line_of_the_same_cell() {
        let mut diagram = Diagram::new();
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Class, "n1 : Person")
                .with_compartments(vec!["name: Tim\nbirthDate: 1955".to_owned()]),
        );
        let text = render_to_string(&diagram);
        assert!(
            text.contains("<TD ALIGN=\"LEFT\" BALIGN=\"LEFT\">name: Tim<BR/>birthDate: 1955</TD>"),
            "{text}"
        );
    }

    #[test]
    fn attached_boxes_touch_the_border_of_their_cluster() {
        let text = render_with(VizConfig::default(), &attached_diagram());
        // The space is around the content, so the attached boxes touch the border
        assert!(text.contains("margin=0;"), "{text}");
        assert!(text.contains("subgraph \"cluster_4_content\""), "{text}");
        assert!(text.contains("\"5\" [shape=hexagon"), "{text}");
        // They are below the content
        assert!(text.contains("\"0\" -> \"5\" [style=\"invis\"]"), "{text}");
        assert!(text.contains("\"1\" -> \"6\" [style=\"invis\"]"), "{text}");
        assert!(text.contains("\"5\" -> \"2\" [label=\":start\"]"), "{text}");
        // The text of `:r2` is white, because the hexagon is dark
        assert!(text.contains("fontcolor=\"White\""), "{text}");
    }

    #[test]
    fn a_flat_triple_box_with_attached_boxes_is_a_cluster() {
        let text = render_with(VizConfig::default(), &attached_to_flat_diagram());
        let start = text.find("subgraph \"cluster_4\"").unwrap_or_else(|| panic!("{text}"));
        let cluster = &text[start..start + text[start..].find("\n  }").unwrap()];
        assert!(cluster.contains("\"4\" [shape=plaintext"), "{text}");
        assert!(cluster.contains("\"6\" [shape=hexagon"), "{text}");
        assert!(
            text.contains("\"5\" -> \"4\" [label=\"reifies\", lhead=\"cluster_4\"]"),
            "{text}"
        );
    }

    #[test]
    fn a_group_is_a_cluster_around_its_members() {
        let text = render_to_string(&group_diagram());
        let group = text.find("subgraph \"cluster_6\"").unwrap();
        let triple = text.find("subgraph \"cluster_5\"").unwrap();
        let name = text.find("\"7\" [shape=box").unwrap();
        let end = text.find("\n  }\n").unwrap();
        assert!(group < triple && triple < name && name < end, "{text}");
        assert!(text.find("\"4\" [").unwrap() < group, "{text}");
        assert!(text.contains("\"7\" -> \"4\" [label=\":creator\"]"), "{text}");
    }
}

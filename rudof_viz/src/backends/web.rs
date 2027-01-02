//! Shared plumbing of the backends that write an interactive HTML page (D3, Cytoscape.js and
//! JointJS). Each page embeds the same JSON view of the [`Diagram`], so the backends differ only
//! in the JavaScript that draws it.

use crate::backends::markup::{spans, strip_links};
use crate::config::{EdgeShape, Layout, VizConfig};
use crate::model::{
    BoxId, ClassSkin, ConnectorKind, Diagram, DiagramBox, Direction, LineType, Nesting, Shape, TripleOutline,
};
use crate::render::RenderError;
use crate::style::{Color, LineStyle};
use serde::Serialize;
use std::io::Write;

/// The `id` of the `<script type="application/json">` element that holds the diagram.
pub(crate) const DATA_ELEMENT_ID: &str = "rudof-diagram-data";

/// The `id` of the `<script type="application/json">` element that holds the drawing options.
pub(crate) const OPTIONS_ELEMENT_ID: &str = "rudof-diagram-options";

/// The Graphviz module that a page loads by default when the layout needs Graphviz. It is an ES
/// module with the WebAssembly code inside.
pub const GRAPHVIZ_SCRIPT_URL: &str = "https://cdn.jsdelivr.net/npm/@hpcc-js/wasm-graphviz@1.30.0/dist/index.js";

/// The space between boxes, in pixels, when the config does not set it.
const DEFAULT_SPACING: u32 = 40;

/// The settings of a [`VizConfig`] for one diagram, with every default resolved, as the page
/// scripts read them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageOptions<'a> {
    pub layout: Layout,
    /// The Graphviz layout program, or `None` for the force layout.
    pub graphviz_engine: Option<&'static str>,
    pub graphviz_url: Option<&'a str>,
    pub edges: EdgeShape,
    /// `"TB"` or `"LR"`.
    pub direction: &'static str,
    pub spacing: u32,
}

impl<'a> PageOptions<'a> {
    /// The settings of `config` for `diagram`. A setting of `config` wins over the hint of
    /// `diagram`, which wins over the default.
    pub fn new(config: &VizConfig, diagram: &Diagram, graphviz_url: &'a str) -> Self {
        let graphviz_engine = config.layout.graphviz_engine();
        let hinted_edges = match diagram.line_type() {
            LineType::Orthogonal => Some(EdgeShape::Orthogonal),
            LineType::Polyline => Some(EdgeShape::Polyline),
            LineType::Default => None,
        };
        let default_edges = if graphviz_engine.is_some() {
            EdgeShape::Spline
        } else {
            EdgeShape::Straight
        };
        PageOptions {
            layout: config.layout,
            graphviz_engine,
            graphviz_url: graphviz_engine.map(|_| graphviz_url),
            edges: config.edges.or(hinted_edges).unwrap_or(default_edges),
            direction: match config.direction.or(diagram.direction()).unwrap_or_default() {
                Direction::LeftToRight => "LR",
                Direction::TopToBottom => "TB",
            },
            spacing: config.spacing.unwrap_or(DEFAULT_SPACING),
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct WebDiagram {
    /// `"TB"` (top to bottom) or `"LR"` (left to right).
    pub direction: &'static str,
    pub nodes: Vec<WebNode>,
    pub edges: Vec<WebEdge>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebNode {
    pub id: String,
    pub label: String,
    /// The name of the shape, such as `"rectangle"` or `"class"`. A `"triple"` or a `"group"`
    /// node is a group around its `members`.
    pub shape: &'static str,
    /// The subject and the object of a triple node, which can be members of several groups. Or the
    /// boxes directly inside a group node.
    pub members: Option<Vec<String>>,
    /// The triple or group node that holds this node in a layout that can only nest boxes, such as
    /// Graphviz clusters. See [`Diagram::nesting`].
    pub parent: Option<String>,
    /// The triple or group node whose border has this node.
    pub attached_to: Option<String>,
    /// The outline of a triple or group node: `"rectangle"` or `"cloud"`.
    pub outline: Option<&'static str>,
    pub href: Option<String>,
    pub compartments: Vec<WebText>,
    pub fill: String,
    pub stroke: String,
    pub text_color: String,
    pub stroke_width: u32,
    /// The style of the outline: `"normal"`, `"bold"`, `"dashed"` or `"dotted"`.
    pub line_style: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebText {
    pub text: String,
    pub href: Option<String>,
    /// The parts of the text, if some of them have a color.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<WebSpan>,
    /// Whether there is a line between the previous text and this one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub separator: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct WebSpan {
    pub text: String,
    pub color: Option<String>,
}

impl WebText {
    fn new(line: &str, separator: bool) -> Self {
        let (spans, href) = spans(line);
        let text = spans.iter().map(|span| span.text.as_str()).collect();
        let is_colored = spans.iter().any(|span| span.color.is_some());
        let spans = spans.into_iter().filter(|_| is_colored).map(|span| WebSpan {
            text: span.text,
            color: span.color.map(|color| color.to_lowercase()),
        });
        WebText {
            text,
            href,
            spans: spans.collect(),
            separator,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    /// `"association"`, `"generalization"` or `"line"`.
    pub kind: &'static str,
    pub label: Option<String>,
    pub href: Option<String>,
    /// A short text near the target end, for example a cardinality.
    pub decoration: Option<String>,
    pub color: String,
    pub text_color: String,
    /// `"normal"`, `"bold"`, `"dashed"` or `"dotted"`.
    pub line_style: &'static str,
}

impl WebDiagram {
    pub fn from_diagram(diagram: &Diagram) -> Self {
        let skin = diagram.class_skin();
        let direction = match diagram.direction() {
            Some(Direction::LeftToRight) => "LR",
            _ => "TB",
        };
        // A group comes before the nodes that it holds.
        let nesting = diagram.nesting();
        let mut nodes = Vec::new();
        for b in diagram.top_level_boxes(&nesting) {
            add_with_parts(&mut nodes, diagram, &nesting, b, skin, 0);
        }
        let attached = diagram.boxes().filter(|b| diagram.host(b.id()).is_some());
        nodes.extend(attached.map(|b| web_node(b, diagram, &nesting, skin)));
        let mut edges: Vec<WebEdge> = diagram
            .connectors()
            .enumerate()
            .map(|(i, c)| {
                let default_color = skin.map(|s| s.arrow_color).unwrap_or(Color::Black);
                let (label, label_href) = match c.label() {
                    Some(l) => {
                        let (text, href) = strip_links(l);
                        (Some(text).filter(|t| !t.trim().is_empty()), href)
                    },
                    None => (None, None),
                };
                let decoration = c
                    .target_decoration()
                    .map(|d| strip_links(d).0.trim().to_owned())
                    .filter(|d| !d.is_empty());
                WebEdge {
                    id: format!("e{i}"),
                    source: c.source().to_string(),
                    target: c.target().to_string(),
                    kind: match c.kind() {
                        ConnectorKind::Association => "association",
                        ConnectorKind::Generalization => "generalization",
                        ConnectorKind::Line => "line",
                    },
                    label,
                    href: c.href().map(str::to_owned).or(label_href),
                    decoration,
                    color: css_color(c.style().map(|s| s.line_color()).unwrap_or(default_color)),
                    text_color: css_color(c.style().map(|s| s.text_color()).unwrap_or(default_color)),
                    line_style: line_style_name(c.style().map(|s| s.line_thickness()).unwrap_or_default()),
                }
            })
            .collect();
        // The predicate of a triple box is an edge between its subject and its object.
        let arrow_color = css_color(skin.map(|s| s.arrow_color).unwrap_or(Color::Black));
        for b in diagram.boxes() {
            if let Some(parts) = b.triple_parts() {
                let (text, text_href) = strip_links(parts.predicate());
                edges.push(WebEdge {
                    id: format!("t{}", b.id()),
                    source: parts.subject().to_string(),
                    target: parts.object().to_string(),
                    kind: "association",
                    label: Some(text).filter(|t| !t.trim().is_empty()),
                    href: parts.predicate_href().map(str::to_owned).or(text_href),
                    decoration: None,
                    color: arrow_color.clone(),
                    text_color: arrow_color.clone(),
                    line_style: "normal",
                });
            }
        }
        WebDiagram {
            direction,
            nodes,
            edges,
        }
    }

    /// The diagram as JSON that is safe to put inside a `<script>` element: `<`, `>` and `&`
    /// are written as `\u` escapes, so a label can't close the element.
    pub fn to_embeddable_json(&self) -> Result<String, RenderError> {
        embeddable_json(self)
    }
}

/// `value` as JSON that is safe to put inside a `<script>` element: `<`, `>` and `&` are written
/// as `\u` escapes, so a string can't close the element.
pub(crate) fn embeddable_json<T: Serialize>(value: &T) -> Result<String, RenderError> {
    let json = serde_json::to_string(value).map_err(|e| RenderError::Other { error: e.to_string() })?;
    Ok(json
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026"))
}

fn line_style_name(style: LineStyle) -> &'static str {
    match style {
        LineStyle::Normal => "normal",
        LineStyle::Bold => "bold",
        LineStyle::Dashed => "dashed",
        LineStyle::Dotted => "dotted",
    }
}

/// Adds `b`, then the boxes that it holds in the `nesting`, at any depth.
fn add_with_parts(
    nodes: &mut Vec<WebNode>,
    diagram: &Diagram,
    nesting: &Nesting,
    b: &DiagramBox,
    skin: Option<ClassSkin>,
    depth: usize,
) {
    let mut node = web_node(b, diagram, nesting, skin);
    node.parent = nesting.parent(b.id()).map(|p| p.to_string());
    nodes.push(node);
    // Nesting has no cycles, but the bound keeps a malformed diagram from looping forever.
    if depth > diagram.boxes().count() {
        return;
    }
    for inner in diagram.held_boxes(nesting, b.id()) {
        add_with_parts(nodes, diagram, nesting, inner, skin, depth + 1);
    }
}

/// The text of box `id`, with triple boxes written as `<< subject predicate object >>`.
fn box_text(diagram: &Diagram, id: BoxId, depth: usize) -> String {
    let Some(b) = diagram.get_box(id) else {
        return String::new();
    };
    match b.triple_parts() {
        Some(parts) if depth <= diagram.boxes().count() => format!(
            "<< {} {} {} >>",
            box_text(diagram, parts.subject(), depth + 1),
            strip_links(parts.predicate()).0,
            box_text(diagram, parts.object(), depth + 1)
        ),
        _ => strip_links(b.title()).0.trim().to_owned(),
    }
}

fn web_node(b: &DiagramBox, diagram: &Diagram, nesting: &Nesting, skin: Option<ClassSkin>) -> WebNode {
    let members = match b.shape() {
        Shape::Triple => Some(b.parts()),
        Shape::Group => Some(diagram.held_boxes(nesting, b.id()).iter().map(|m| m.id()).collect()),
        _ => None,
    };
    let (label, title_href) = match b.shape() {
        Shape::Triple => (box_text(diagram, b.id(), 0), None),
        _ => strip_links(b.title()),
    };
    let href = b.href().map(str::to_owned).or(title_href);
    let rule = b
        .stereotype()
        .and_then(|st| diagram.style_sheet().rules().find(|r| r.name() == st));
    // A compartment of several lines gives one line of the box for each
    let compartments = b
        .compartments()
        .iter()
        .enumerate()
        .flat_map(|(i, compartment)| {
            let lines = compartment.split('\n').enumerate();
            lines.map(move |(j, line)| WebText::new(line, b.separators() && i > 0 && j == 0))
        })
        .collect();
    let (fill, stroke, stroke_width) = match b.shape() {
        // The rule of its stereotype, then the class skin of the diagram
        Shape::Class | Shape::Untitled => {
            let skin = skin.unwrap_or_default();
            (
                rule.and_then(|r| r.background_color()).unwrap_or(skin.background_color),
                rule.and_then(|r| r.line_color()).unwrap_or(skin.border_color),
                1,
            )
        },
        _ => (
            rule.and_then(|r| r.background_color()).unwrap_or(Color::White),
            rule.and_then(|r| r.line_color()).unwrap_or(Color::Black),
            // Style sheets use PlantUML thicknesses, which are too wide for a web page.
            rule.and_then(|r| r.line_thickness()).unwrap_or(1).clamp(1, 3),
        ),
    };
    let host = diagram.host(b.id());
    WebNode {
        id: b.id().to_string(),
        label,
        shape: match b.shape() {
            Shape::Rectangle => "rectangle",
            Shape::Cloud => "cloud",
            Shape::Class => "class",
            Shape::Triple => "triple",
            Shape::Untitled => "untitled",
            Shape::Hexagon => "hexagon",
            Shape::Barrel => "barrel",
            Shape::Ellipse => "ellipse",
            Shape::RoundedRectangle => "rounded",
            Shape::Text => "text",
            Shape::Group => "group",
        },
        members: members.map(|ids| ids.iter().map(ToString::to_string).collect()),
        parent: None,
        attached_to: host.map(|host| host.to_string()),
        outline: b.outline().map(|outline| match outline {
            TripleOutline::Rectangle => "rectangle",
            TripleOutline::Cloud => "cloud",
        }),
        href,
        compartments,
        fill: css_color(fill),
        stroke: css_color(stroke),
        text_color: css_color(rule.and_then(|r| r.text_color()).unwrap_or(match host {
            Some(_) => fill.contrast(),
            None => Color::Black,
        })),
        stroke_width,
        line_style: line_style_name(rule.and_then(|r| r.line_style()).unwrap_or_default()),
    }
}

/// The CSS name of `color`. CSS color names are case insensitive, so this is the lowercase
/// version of [`Color::name`].
fn css_color(color: Color) -> String {
    color.name().to_lowercase()
}

/// The parts of the page that change from one backend to another.
pub(crate) struct PageSpec<'a> {
    /// The name of the library, shown in the `<title>` and the help line.
    pub library: &'a str,
    /// The URLs of the scripts to load, in order.
    pub script_urls: &'a [&'a str],
    /// Extra CSS rules.
    pub style: &'a str,
    /// The JavaScript that draws `diagram` (a parsed [`WebDiagram`]) inside `#diagram`.
    pub script: &'a str,
    /// Drawing options as embeddable JSON (see [`embeddable_json`]), usually a [`PageOptions`].
    /// The script reads them as `options`.
    pub options: String,
}

/// Writes a standalone HTML page that draws `diagram` with the library of `spec`.
pub(crate) fn write_page<W: Write>(diagram: &Diagram, spec: &PageSpec<'_>, writer: &mut W) -> Result<(), RenderError> {
    let json = WebDiagram::from_diagram(diagram).to_embeddable_json()?;
    writeln!(writer, "<!DOCTYPE html>")?;
    writeln!(writer, "<html lang=\"en\">")?;
    writeln!(writer, "<head>")?;
    writeln!(writer, "<meta charset=\"utf-8\">")?;
    writeln!(
        writer,
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
    )?;
    writeln!(writer, "<meta name=\"generator\" content=\"rudof\">")?;
    writeln!(writer, "<title>rudof diagram ({})</title>", escape_html(spec.library))?;
    for url in spec.script_urls {
        writeln!(writer, "<script src=\"{}\"></script>", escape_html(url))?;
    }
    writeln!(writer, "<style>")?;
    writeln!(
        writer,
        "html, body {{ margin: 0; height: 100%; background: white; color: black; font-family: Helvetica, Arial, sans-serif; }}"
    )?;
    writeln!(writer, "#diagram {{ position: absolute; inset: 0; overflow: hidden; }}")?;
    writeln!(
        writer,
        "#help {{ position: absolute; left: 8px; bottom: 8px; font-size: 12px; color: #555; background: rgba(255, 255, 255, 0.8); padding: 2px 6px; pointer-events: none; }}"
    )?;
    writeln!(writer, "{}", spec.style)?;
    writeln!(writer, "</style>")?;
    writeln!(writer, "</head>")?;
    writeln!(writer, "<body>")?;
    writeln!(writer, "<div id=\"diagram\"></div>")?;
    writeln!(
        writer,
        "<div id=\"help\">Drag the boxes to move them. Scroll to zoom. Drag the background to pan. Double-click a box to open its link.</div>"
    )?;
    writeln!(
        writer,
        "<script id=\"{DATA_ELEMENT_ID}\" type=\"application/json\">{json}</script>"
    )?;
    writeln!(
        writer,
        "<script id=\"{OPTIONS_ELEMENT_ID}\" type=\"application/json\">{}</script>",
        spec.options
    )?;
    writeln!(writer, "<script>")?;
    writeln!(writer, "\"use strict\";")?;
    writeln!(
        writer,
        "const diagram = JSON.parse(document.getElementById(\"{DATA_ELEMENT_ID}\").textContent);"
    )?;
    writeln!(
        writer,
        "const options = JSON.parse(document.getElementById(\"{OPTIONS_ELEMENT_ID}\").textContent);"
    )?;
    writeln!(writer, "{COMMON_SCRIPT}")?;
    writeln!(writer, "{}", spec.script)?;
    writeln!(writer, "</script>")?;
    writeln!(writer, "</body>")?;
    writeln!(writer, "</html>")?;
    Ok(())
}

/// Helpers that every backend script can use.
const COMMON_SCRIPT: &str = r#"const FONT_SIZE = 12;
const FONT = FONT_SIZE + "px Helvetica, Arial, sans-serif";
const BOLD_FONT = "bold " + FONT;
const LINE_HEIGHT = 16;
const PADDING = 8;
const measureContext = document.createElement("canvas").getContext("2d");
function textWidth(text, font) {
  measureContext.font = font || FONT;
  return measureContext.measureText(text).width;
}
// The space between the border of a triple box and the boxes inside it.
const GROUP_PADDING = 16;
// A figure around any number of boxes, such as a named graph. It needs space for triple boxes that have
// boxes on their border.
function isFigure(node) {
  return node.shape === "group";
}
function paddingOf(node) {
  return isFigure(node) ? 28 : GROUP_PADDING;
}
// The width of the two sides of a hexagon or of a barrel.
const SIDE = 24;
// A box with compartments, with or without a title.
function isClass(node) {
  return node.shape === "class" || node.shape === "untitled";
}
// The width of one side. The small boxes on the border of a triple box have smaller sides.
function sideOf(width) {
  return Math.min(SIDE / 2, width / 4);
}
// The outline of a hexagon or of a barrel as an SVG path, with its center at (x, y).
function outlinePath(shape, width, height, x, y) {
  const l = x - width / 2, r = x + width / 2, t = y - height / 2, b = y + height / 2, k = sideOf(width);
  return shape === "hexagon"
    ? `M${l + k},${t}H${r - k}L${r},${y}L${r - k},${b}H${l + k}L${l},${y}Z`
    : `M${l + k},${t}H${r - k}Q${r},${t} ${r},${y}Q${r},${b} ${r - k},${b}H${l + k}Q${l},${b} ${l},${y}Q${l},${t} ${l + k},${t}Z`;
}
function isGroup(node) {
  return node.shape === "triple" || isFigure(node);
}
// Whether a layout places the node. A triple box follows its members, and a box on the border of a
// triple box follows that triple box.
function isFree(node) {
  return !isGroup(node) && !node.attachedTo;
}
// The size of the box of a node, from its texts. A triple box takes the size of its content.
function nodeSize(node) {
  if (node.block) { return node.block; }
  if (isGroup(node)) {
    return { width: 0, height: 0 };
  }
  if (node.attachedTo) {
    const text = node.label.trim();
    return text ? { width: textWidth(text) + SIDE + 4, height: 20 } : { width: 26, height: 18 };
  }
  if (isClass(node)) {
    const title = node.shape === "class";
    const widths = (title ? [textWidth(node.label, BOLD_FONT)] : []).concat(node.compartments.map(c => textWidth(c.text)));
    return {
      width: Math.max(title ? 80 : 40, Math.max(0, ...widths) + 2 * PADDING),
      height: LINE_HEIGHT * Math.max(1, (title ? 1 : 0) + node.compartments.length) + 2 * PADDING
        + (title && node.compartments.length > 0 ? PADDING : 0)
    };
  }
  const side = node.shape === "hexagon" || node.shape === "barrel" ? SIDE : 0;
  const width = Math.max(40, textWidth(node.label) + 2 * PADDING + side);
  const height = LINE_HEIGHT + 2 * PADDING;
  return node.shape === "cloud" || node.shape === "ellipse" ? { width: width * 1.3, height: height * 1.4 } : { width: width, height: height };
}
// The groups of the diagram. A triple box is a group around its members, its subject and its
// object. A box can be a member of several groups, and a group can be a member of another group.
function groupInfo(nodes) {
  const byId = new Map(nodes.map(n => [n.id, n]));
  const members = new Map();
  const groupsOf = new Map();
  nodes.filter(isGroup).forEach(n => {
    const list = (n.members || []).filter(id => byId.has(id) && id !== n.id);
    members.set(n.id, list);
    list.forEach(id => {
      if (!groupsOf.has(id)) { groupsOf.set(id, []); }
      groupsOf.get(id).push(n.id);
    });
  });
  // The boxes reached from `id` through `next`, `id` included. It stops at cycles.
  function reach(id, next) {
    const seen = new Set();
    const walk = x => { if (!seen.has(x)) { seen.add(x); (next.get(x) || []).forEach(walk); } };
    walk(id);
    return seen;
  }
  // The boxes inside a group, at any depth, that are not groups.
  const leaves = id => [...reach(id, members)].filter(x => !members.has(x));
  // The groups that hold `id`, at any depth.
  const containers = id => [...reach(id, groupsOf)].filter(x => x !== id);
  // Whether two boxes are members of the same triple box.
  const together = (a, b) => (groupsOf.get(a) || []).some(g => !isFigure(byId.get(g)) && (groupsOf.get(b) || []).includes(g));
  // A group that Graphviz can draw as a cluster: it holds all its members, as `parent` says.
  const isCluster = id => members.has(id) && members.get(id).length > 0 && members.get(id).every(m => byId.get(m).parent === id);
  // The boxes on the border of each group.
  const attached = new Map();
  nodes.filter(n => n.attachedTo && byId.has(n.attachedTo)).forEach(n => {
    if (!attached.has(n.attachedTo)) { attached.set(n.attachedTo, []); }
    attached.get(n.attachedTo).push(n);
  });
  const host = id => (byId.get(id) && byId.get(id).attachedTo) || id;
  // The box that an edge to `id` attaches to in a layout of boxes only: the first box inside a group.
  function anchor(id) {
    let current = host(id);
    for (let i = 0; members.has(current) && members.get(current).length > 0 && i <= nodes.length; i++) {
      current = members.get(current)[0];
    }
    return current;
  }
  // The number of groups inside each other, from a box that is not a group.
  const heights = new Map();
  function height(id) {
    if (!members.has(id)) { return 0; }
    if (!heights.has(id)) {
      heights.set(id, 0);
      heights.set(id, 1 + Math.max(0, ...members.get(id).map(height)));
    }
    return heights.get(id);
  }
  // From the innermost group to the outermost, so a group can fit around the groups inside it.
  const groups = nodes.filter(isGroup).map(n => n.id).sort((a, b) => height(a) - height(b));
  return {
    members: members, groupsOf: groupsOf, leaves: leaves, containers: containers, together: together,
    isCluster: isCluster, anchor: anchor, groups: groups, attached: attached, host: host,
    isFigure: id => byId.has(id) && isFigure(byId.get(id))
  };
}
// Places the boxes that are on the border of the triple boxes, each one at the side of the boxes that
// its edges join. `boxOf` gives the center and the size of a node. Returns the centers by id.
function placeAttached(info, edges, boxOf) {
  const centers = new Map();
  info.attached.forEach((boxes, group) => {
    const g = boxOf(group);
    const sides = { top: [], bottom: [], left: [], right: [] };
    boxes.forEach(n => {
      // Where its edges go, on average
      let dx = 0, dy = 0;
      edges.filter(e => e.kind !== "line").forEach(e => {
        const other = e.source === n.id ? e.target : e.target === n.id ? e.source : null;
        if (other === null || info.host(other) === group) { return; }
        const b = boxOf(info.host(other));
        dx += b.x - g.x;
        dy += b.y - g.y;
      });
      if (dx === 0 && dy === 0) { dy = 1; }
      // A name on the left or the right of a figure would cover the boxes inside
      const vertical = info.isFigure(group) || Math.abs(dy) * g.width >= Math.abs(dx) * g.height;
      const at = vertical ? g.x + dx / (Math.abs(dy) || 1) * g.height / 2 : g.y + dy / Math.abs(dx) * g.width / 2;
      sides[vertical ? (dy < 0 ? "top" : "bottom") : (dx < 0 ? "left" : "right")].push({ node: n, at: at });
    });
    Object.entries(sides).forEach(([side, items]) => {
      const vertical = side === "top" || side === "bottom";
      const half = i => nodeSize(items[i].node)[vertical ? "width" : "height"] / 2;
      const low = vertical ? g.x - g.width / 2 : g.y - g.height / 2;
      const high = vertical ? g.x + g.width / 2 : g.y + g.height / 2;
      const gap = 8;
      // In order along the side, without overlaps and away from the corners
      items.sort((a, b) => a.at - b.at);
      items.forEach((item, i) => {
        item.at = Math.max(item.at, i === 0 ? low + gap + half(0) : items[i - 1].at + half(i - 1) + gap + half(i));
      });
      for (let i = items.length - 1; i >= 0; i--) {
        items[i].at = Math.min(items[i].at, i === items.length - 1 ? high - gap - half(i) : items[i + 1].at - half(i + 1) - gap - half(i));
      }
      items.forEach(item => centers.set(item.node.id, vertical
        ? { x: item.at, y: side === "top" ? g.y - g.height / 2 : g.y + g.height / 2 }
        : { x: side === "left" ? g.x - g.width / 2 : g.x + g.width / 2, y: item.at }));
    });
  });
  return centers;
}
// The box, as a center and a size, around boxes given as centers and sizes.
function enclose(boxes, padding) {
  padding = padding || GROUP_PADDING;
  if (boxes.length === 0) { return { x: 0, y: 0, width: 0, height: 0 }; }
  const left = Math.min(...boxes.map(b => b.x - b.width / 2)) - padding;
  const right = Math.max(...boxes.map(b => b.x + b.width / 2)) + padding;
  const top = Math.min(...boxes.map(b => b.y - b.height / 2)) - padding;
  const bottom = Math.max(...boxes.map(b => b.y + b.height / 2)) + padding;
  return { x: (left + right) / 2, y: (top + bottom) / 2, width: right - left, height: bottom - top };
}
// Moves the boxes that overlap a triple box they are not inside, for the layouts without physics.
// `positions` holds the center of every box that is not a group.
function separateGroups(nodes, info, positions) {
  const byId = new Map(nodes.map(n => [n.id, n]));
  const box = id => Object.assign({}, nodeSize(byId.get(id)), positions.get(id));
  for (let round = 0; round < 50; round++) {
    let moved = false;
    const groupBoxes = new Map();
    info.groups.forEach(g => groupBoxes.set(g, enclose(info.members.get(g).map(id => groupBoxes.get(id) || box(id)), paddingOf(byId.get(g)))));
    groupBoxes.forEach((g, gid) => {
      const inside = new Set(info.leaves(gid));
      nodes.forEach(n => {
        if (!isFree(n) || inside.has(n.id)) { return; }
        const b = box(n.id), dx = b.x - g.x, dy = b.y - g.y;
        const ox = (g.width + b.width) / 2 + GROUP_PADDING - Math.abs(dx);
        const oy = (g.height + b.height) / 2 + GROUP_PADDING - Math.abs(dy);
        if (ox <= 0 || oy <= 0) { return; }
        const p = positions.get(n.id);
        if (ox < oy) { p.x += dx < 0 ? -ox : ox; } else { p.y += dy < 0 ? -oy : oy; }
        moved = true;
      });
    });
    if (!moved) { return; }
  }
}
// The edges with the groups at their ends replaced by a box inside them, for the layouts that
// only place boxes.
function leafEdges(edges, info) {
  return edges.map(e => Object.assign({}, e, { source: info.anchor(e.source), target: info.anchor(e.target) }));
}
function openLink(href) {
  if (href) { window.open(href, "_blank", "noopener"); }
}
function dashArray(lineStyle) {
  if (lineStyle === "dashed") { return "6,4"; }
  if (lineStyle === "dotted") { return "2,3"; }
  return null;
}
function lineWidth(lineStyle) {
  return lineStyle === "bold" ? 2.5 : 1.2;
}
// Places the nodes in layers that follow the edges, as a first position before the user moves them.
// `gap` is the space between two nodes of a layer, in pixels.
function layeredLayout(nodes, edges, direction, gap) {
  const outgoing = new Map(nodes.map(n => [n.id, []]));
  edges.forEach(e => { if (e.source !== e.target && outgoing.has(e.source)) { outgoing.get(e.source).push(e.target); } });
  const layer = new Map();
  const visiting = new Set();
  function depth(id) {
    if (layer.has(id)) { return layer.get(id); }
    if (visiting.has(id)) { return 0; }
    visiting.add(id);
    let d = 0;
    (outgoing.get(id) || []).forEach(t => { d = Math.max(d, depth(t) + 1); });
    visiting.delete(id);
    layer.set(id, d);
    return d;
  }
  nodes.forEach(n => depth(n.id));
  const maxLayer = Math.max(0, ...layer.values());
  const layers = [];
  nodes.forEach(n => {
    const l = maxLayer - layer.get(n.id);
    (layers[l] = layers[l] || []).push(n);
  });
  const positions = new Map();
  gap = gap || 60;
  let offset = 40;
  layers.forEach(members => {
    const sizes = members.map(nodeSize);
    const thickness = Math.max(...sizes.map(s => direction === "LR" ? s.width : s.height));
    let cursor = 40;
    members.forEach((n, i) => {
      const s = sizes[i];
      const along = direction === "LR" ? s.height : s.width;
      positions.set(n.id, direction === "LR"
        ? { x: offset + thickness / 2, y: cursor + along / 2 }
        : { x: cursor + along / 2, y: offset + thickness / 2 });
      cursor += along + gap;
    });
    offset += thickness + gap * 1.5;
  });
  return positions;
}
// The first position of the boxes without Graphviz. The boxes of a figure are placed together, and the
// figure is then one box for the rest of the diagram.
function startLayout(nodes, info, edges) {
  const gap = options.spacing * 1.5;
  const links = leafEdges(edges, info);
  const figures = nodes.filter(isFigure);
  if (figures.length === 0) { return layeredLayout(nodes.filter(isFree), links, options.direction, gap); }
  const byId = new Map(nodes.map(n => [n.id, n]));
  const figureOf = new Map();
  const blocks = new Map();
  const positions = new Map();
  figures.forEach(f => {
    const inside = nodes.filter(n => !n.attachedTo && info.containers(n.id).includes(f.id));
    const free = inside.filter(isFree);
    const ids = new Set(free.map(n => n.id));
    ids.forEach(id => figureOf.set(id, f.id));
    const inner = layeredLayout(free, links.filter(l => ids.has(l.source) && ids.has(l.target)), options.direction, gap);
    separateGroups(inside, groupInfo(inside), inner);
    const fitted = id => info.members.has(id)
      ? enclose(info.members.get(id).map(fitted), paddingOf(byId.get(id)))
      : Object.assign({}, nodeSize(byId.get(id)), inner.get(id));
    blocks.set(f.id, { box: fitted(f.id), inner: inner });
  });
  const place = id => figureOf.get(id) || id;
  const outer = nodes.filter(n => isFree(n) && !figureOf.has(n.id)).concat(figures.map(f => ({ id: f.id, block: blocks.get(f.id).box })));
  const outerLinks = links.map(l => ({ source: place(l.source), target: place(l.target) }));
  layeredLayout(outer, outerLinks, options.direction, gap).forEach((p, id) => {
    const block = blocks.get(id);
    if (!block) { positions.set(id, p); return; }
    block.inner.forEach((q, member) => positions.set(member, { x: q.x - block.box.x + p.x, y: q.y - block.box.y + p.y }));
  });
  return positions;
}
// Adds `text` to the help line of the page.
function note(text) {
  const help = document.getElementById("help");
  if (help) { help.textContent += " " + text; }
}

// The nodes that are not boxes for Graphviz, so that the edges end at their border.
const GRAPHVIZ_SHAPES = { cloud: ", shape=ellipse", ellipse: ", shape=ellipse", barrel: ", shape=ellipse", hexagon: ", shape=hexagon" };
// Asks Graphviz to place `nodes`, which already have their `width` and `height`, and to route
// `links`. Returns the center of each node and the route of each link, by id.
async function graphvizLayout(nodes, links) {
  const { Graphviz } = await import(options.graphvizUrl);
  const graphviz = await Graphviz.load();
  const inches = px => (px / 72).toFixed(4);
  const quote = text => JSON.stringify(String(text));
  const splines = { straight: "line", curved: "curved", spline: "spline", polyline: "polyline", orthogonal: "ortho" }[options.edges];
  const dot = [
    "digraph rudof {",
    `graph [rankdir=${options.direction}, splines=${splines}, nodesep=${inches(options.spacing)}, ranksep=${inches(options.spacing * 1.5)}, overlap=false, sep="+${Math.round(options.spacing / 2)}"];`,
    "node [shape=box, fixedsize=true, label=\"\", margin=0];",
    "edge [fontname=\"Helvetica\", fontsize=11, labeldistance=2];"
  ];
  // Orthogonal routing ignores edge labels, but places external labels next to the edges.
  const labelAttr = splines === "ortho" ? "xlabel" : "label";
  if (splines === "ortho") { dot.push("graph [forcelabels=true];"); }
  // A triple box that holds all its members is a cluster, and edges to it end at its border. The
  // page places the other triple boxes around their members.
  const info = groupInfo(nodes);
  const byId = new Map(nodes.map(n => [n.id, n]));
  const cluster = id => "cluster_" + id;
  if (info.groups.length > 0) { dot.push("graph [compound=true];"); }
  function writeNode(n) {
    if (!isGroup(n)) {
      dot.push(`${quote(n.id)} [width=${inches(n.width)}, height=${inches(n.height)}${GRAPHVIZ_SHAPES[n.shape] || ""}];`);
      return;
    }
    if (!info.isCluster(n.id)) { return; }
    dot.push(`subgraph ${quote(cluster(n.id))} {`, `margin=${paddingOf(n)};`);
    const parts = info.members.get(n.id);
    parts.forEach(id => writeNode(byId.get(id)));
    // Side by side, as in `subject -> object`, when the direction is from top to bottom.
    if (options.direction === "TB" && !isFigure(n) && parts.length === 2 && parts.every(id => !isGroup(byId.get(id)))) {
      dot.push(`{ rank=same; ${parts.map(quote).join("; ")}; }`);
    }
    dot.push("}");
  }
  nodes.filter(n => !n.attachedTo && (!n.parent || !byId.has(n.parent))).forEach(writeNode);
  // The end of an edge in Graphviz, and whether the route of the edge can be kept.
  function end(id) {
    const host = info.host(id);
    let current = host;
    for (let i = 0; info.isCluster(current) && i <= nodes.length; i++) { current = info.members.get(current)[0]; }
    // Graphviz does not know the boxes on the border of a group.
    return isGroup(byId.get(current)) ? { id: info.anchor(current), exact: false } : { id: current, exact: host === id };
  }
  // Graphviz routes these edges to a box inside a group, so the page draws them itself.
  const unrouted = new Set();
  links.forEach(l => {
    const attrs = ["id=" + quote(l.id)];
    if (l.kind === "line") { attrs.push("arrowhead=none"); }
    if (l.label) { attrs.push(labelAttr + "=" + quote(l.label)); }
    if (l.decoration) { attrs.push("headlabel=" + quote(l.decoration)); }
    const source = end(l.source), target = end(l.target);
    if (!source.exact || !target.exact) { unrouted.add(l.id); }
    const tail = info.host(l.source), head = info.host(l.target);
    if (info.isCluster(tail)) { attrs.push("ltail=" + quote(cluster(tail))); }
    if (info.isCluster(head)) { attrs.push("lhead=" + quote(cluster(head))); }
    dot.push(`${quote(source.id)} -> ${quote(target.id)} [${attrs.join(", ")}];`);
  });
  dot.push("}");
  const result = JSON.parse(graphviz.layout(dot.join("\n"), "json", options.graphvizEngine));
  // Graphviz puts y = 0 at the bottom, SVG at the top.
  const top = Number(result.bb.split(",")[3]);
  const point = (x, y) => ({ x: Number(x), y: top - Number(y) });
  const pointOf = text => text ? point(...text.split(",")) : null;
  const positions = new Map();
  // The size of each triple box, from its cluster.
  const sizes = new Map();
  (result.objects || []).forEach(o => {
    if (o.pos) { positions.set(o.name, pointOf(o.pos)); }
    if (o.bb && typeof o.name === "string" && o.name.startsWith("cluster_")) {
      const [x1, y1, x2, y2] = o.bb.split(",").map(Number);
      const id = o.name.slice("cluster_".length);
      positions.set(id, point((x1 + x2) / 2, (y1 + y2) / 2));
      sizes.set(id, { width: x2 - x1, height: y2 - y1 });
    }
  });
  // The other triple boxes enclose their members.
  info.groups.filter(id => !positions.has(id)).forEach(id => {
    const boxes = info.members.get(id).filter(m => positions.has(m))
      .map(m => Object.assign({}, sizes.get(m) || byId.get(m), positions.get(m)));
    const box = enclose(boxes, paddingOf(byId.get(id)));
    positions.set(id, { x: box.x, y: box.y });
    sizes.set(id, { width: box.width, height: box.height });
  });
  const routes = new Map();
  (result.edges || []).forEach(e => {
    if (!e.id || !e.pos || unrouted.has(e.id)) { return; }
    let start = null, end = null;
    const points = [];
    e.pos.split(";")[0].trim().split(/\s+/).forEach(token => {
      const p = token.split(",");
      if (p[0] === "s") { start = point(p[1], p[2]); }
      else if (p[0] === "e") { end = point(p[1], p[2]); }
      else { points.push(point(p[0], p[1])); }
    });
    if (points.length === 0) { return; }
    let path = (start ? `M${start.x},${start.y}L` : "M") + `${points[0].x},${points[0].y}`;
    for (let i = 1; i + 2 < points.length; i += 3) {
      path += `C${points[i].x},${points[i].y} ${points[i + 1].x},${points[i + 1].y} ${points[i + 2].x},${points[i + 2].y}`;
    }
    if (end) { path += `L${end.x},${end.y}`; }
    // The points where the pieces of the route meet: the bends of a polyline or orthogonal route.
    const bends = points.filter((p, i) => i % 3 === 0 && i > 0 && i < points.length - 1);
    // Where the route leaves its source box and where its arrow ends.
    const tail = start || points[0], head = end || points[points.length - 1];
    routes.set(e.id, { path: path, points: points, bends: bends, tail: tail, head: head, label: pointOf(e.lp || e.xlp), decoration: pointOf(e.head_lp) });
  });
  if (nodes.some(n => !n.attachedTo && !positions.has(n.id))) { throw new Error("Graphviz did not place every box"); }
  return { positions: positions, routes: routes, sizes: sizes };
}
// Runs Graphviz if the layout needs it. Returns null for the force layout, or if Graphviz fails.
async function placeWithGraphviz(nodes, links) {
  if (!options.graphvizEngine || nodes.length === 0) { return null; }
  try {
    return await graphvizLayout(nodes, links);
  } catch (error) {
    console.warn("rudof: the Graphviz layout failed, so the page uses the force layout", error);
    note("Graphviz could not run, so the diagram uses the force layout.");
    return null;
  }
}
// Gives each link an `index` among the links between the same two nodes, and a `bend` in pixels,
// so that these links get different curves and do not overlap.
function assignBends(links) {
  const baseBend = options.edges === "curved" || options.edges === "spline" ? 30 : 0;
  const pairs = new Map();
  links.forEach(l => {
    const key = [l.source, l.target].sort().join(" ");
    if (!pairs.has(key)) { pairs.set(key, []); }
    pairs.get(key).push(l);
  });
  pairs.forEach(group => group.forEach((l, i) => {
    l.index = i;
    l.bend = (baseBend + (i - (group.length - 1) / 2) * 40) * (l.source < l.target ? 1 : -1);
  }));
}
// The point in the middle of a cubic Bezier curve, for a route of one piece.
function middleOfCurve(points) {
  if (points.length < 4) { return null; }
  const [a, b, c, d] = points;
  return { x: (a.x + 3 * b.x + 3 * c.x + d.x) / 8, y: (a.y + 3 * b.y + 3 * c.y + d.y) / 8 };
}
"#;

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::{DATA_ELEMENT_ID, OPTIONS_ELEMENT_ID};
    use crate::model::{BoxId, ClassSkin, Connector, ConnectorKind, Diagram, DiagramBox, Shape};
    use crate::style::{ArrowStyle, Color, LineStyle, StyleRule, StyleSheet};

    /// A diagram with every kind of box and connector.
    pub fn sample_diagram() -> Diagram {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(
            StyleRule::new("uri")
                .with_background_color(Color::LightBlue)
                .with_line_color(Color::Blue)
                .with_line_thickness(10),
        );
        let mut diagram = Diagram::new().with_style_sheet(sheet).with_class_skin(ClassSkin {
            border_color: Color::Black,
            background_color: Color::LightGreen,
            arrow_color: Color::Gray,
        });
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Class, ":Person")
                .with_href("http://example.org/Person")
                .with_compartments(vec!["[[http://schema.org/name schema:name]] : xsd:string".to_owned()]),
        );
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":Employee"));
        diagram.add_box(
            DiagramBox::new(BoxId::new(2), Shape::Rectangle, "[[http://example.org/alice ex:alice]]")
                .with_stereotype("uri"),
        );
        diagram.add_box(DiagramBox::new(
            BoxId::new(3),
            Shape::Cloud,
            "</script><script>alert(1)</script>",
        ));
        diagram.add_connector(Connector::new(
            BoxId::new(1),
            BoxId::new(0),
            ConnectorKind::Generalization,
        ));
        diagram.add_connector(
            Connector::new(BoxId::new(0), BoxId::new(0), ConnectorKind::Association)
                .with_label(":knows")
                .with_target_decoration(" * ")
                .with_style(
                    ArrowStyle::new()
                        .with_line_color(Color::Blue)
                        .with_text_color(Color::Red)
                        .with_line_thickness(LineStyle::Dashed),
                ),
        );
        diagram.add_connector(Connector::new(BoxId::new(2), BoxId::new(3), ConnectorKind::Association));
        diagram
    }

    /// The diagram that a page embeds, parsed back from its JSON.
    pub fn embedded_json(html: &str) -> serde_json::Value {
        let marker = format!("<script id=\"{DATA_ELEMENT_ID}\" type=\"application/json\">");
        let start = html.find(&marker).expect("the page has a data element") + marker.len();
        let end = start + html[start..].find("</script>").expect("the data element is closed");
        serde_json::from_str(&html[start..end]).expect("the data element holds JSON")
    }

    /// The options that a page embeds, parsed back from its JSON.
    pub fn embedded_options(html: &str) -> serde_json::Value {
        let marker = format!("<script id=\"{OPTIONS_ELEMENT_ID}\" type=\"application/json\">");
        let start = html.find(&marker).expect("the page has an options element") + marker.len();
        let end = start + html[start..].find("</script>").expect("the options element is closed");
        serde_json::from_str(&html[start..end]).expect("the options element holds JSON")
    }

    /// Checks what every interactive page has in common, and returns the embedded diagram.
    pub fn check_page(html: &str, script_url: &str) -> serde_json::Value {
        assert!(html.starts_with("<!DOCTYPE html>"), "not an HTML page: {html}");
        assert!(html.trim_end().ends_with("</html>"));
        assert!(
            html.contains(&format!("<script src=\"{script_url}\"></script>")),
            "the page doesn't load {script_url}"
        );
        // The only closing script tags are the page's own: the library, the data and the code.
        assert!(!html.contains("<script>alert(1)"), "a label escaped its element");
        embedded_json(html)
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::sample_diagram;
    use super::*;
    use crate::model::{BoxId, Diagram, DiagramBox, Shape};

    fn json_of(diagram: &Diagram) -> serde_json::Value {
        serde_json::from_str(&WebDiagram::from_diagram(diagram).to_embeddable_json().unwrap()).unwrap()
    }

    #[test]
    fn describes_every_box() {
        let json = json_of(&sample_diagram());
        let nodes = json["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 4);
        assert_eq!(nodes[0]["id"], "0");
        assert_eq!(nodes[0]["label"], ":Person");
        assert_eq!(nodes[0]["shape"], "class");
        assert_eq!(nodes[0]["href"], "http://example.org/Person");
        assert_eq!(nodes[0]["fill"], "lightgreen");
        assert_eq!(nodes[0]["stroke"], "black");
        assert_eq!(nodes[3]["shape"], "cloud");
        assert_eq!(nodes[3]["label"], "</script><script>alert(1)</script>");
    }

    #[test]
    fn removes_links_from_texts_and_keeps_their_urls() {
        let json = json_of(&sample_diagram());
        let person = &json["nodes"][0];
        assert_eq!(person["compartments"][0]["text"], "schema:name : xsd:string");
        assert_eq!(person["compartments"][0]["href"], "http://schema.org/name");
        let alice = &json["nodes"][2];
        assert_eq!(alice["label"], "ex:alice");
        assert_eq!(alice["href"], "http://example.org/alice");
    }

    #[test]
    fn styles_boxes_with_the_style_sheet() {
        let json = json_of(&sample_diagram());
        let alice = &json["nodes"][2];
        assert_eq!(alice["shape"], "rectangle");
        assert_eq!(alice["fill"], "lightblue");
        assert_eq!(alice["stroke"], "blue");
        assert_eq!(alice["strokeWidth"], 3);
    }

    #[test]
    fn describes_every_connector() {
        let json = json_of(&sample_diagram());
        let edges = json["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 3);
        assert_eq!(edges[0]["kind"], "generalization");
        assert_eq!(edges[0]["source"], "1");
        assert_eq!(edges[0]["target"], "0");
        assert_eq!(edges[0]["color"], "gray");
        assert_eq!(edges[1]["kind"], "association");
        assert_eq!(edges[1]["label"], ":knows");
        assert_eq!(edges[1]["decoration"], "*");
        assert_eq!(edges[1]["color"], "blue");
        assert_eq!(edges[1]["textColor"], "red");
        assert_eq!(edges[1]["lineStyle"], "dashed");
        assert!(edges[2]["label"].is_null());
        assert_eq!(edges[2]["lineStyle"], "normal");
    }

    #[test]
    fn a_triple_box_is_a_group_with_its_subject_and_object_inside() {
        let json = json_of(&crate::backends::fixtures::nested_triple_diagram());
        let nodes = json["nodes"].as_array().unwrap();
        // A group comes before the nodes inside it: the subject, then the object.
        let ids: Vec<_> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["0", "5", "1", "4", "2", "3"]);
        let node = |id: &str| nodes.iter().find(|n| n["id"] == id).unwrap();
        assert_eq!(node("5")["shape"], "triple");
        assert_eq!(node("5")["outline"], "rectangle");
        assert_eq!(node("5")["parent"], serde_json::Value::Null);
        assert_eq!(node("5")["label"], "<< :alice :knows << :bob :age 23 >> >>");
        assert_eq!(node("4")["shape"], "triple");
        assert_eq!(node("4")["outline"], "cloud");
        assert_eq!(node("4")["parent"], "5");
        assert_eq!(node("4")["lineStyle"], "dashed");
        assert_eq!(node("1")["parent"], "5");
        assert_eq!(node("2")["parent"], "4");
        assert_eq!(node("1")["outline"], serde_json::Value::Null);
        assert_eq!(node("5")["members"], serde_json::json!(["1", "4"]));
        assert_eq!(node("4")["members"], serde_json::json!(["2", "3"]));
        assert_eq!(node("1")["members"], serde_json::Value::Null);
    }

    #[test]
    fn a_node_in_two_triple_boxes_is_one_node_that_is_a_member_of_both() {
        let json = json_of(&crate::backends::fixtures::shared_subject_diagram());
        let nodes = json["nodes"].as_array().unwrap();
        let mut ids: Vec<_> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec!["0", "1", "2", "3", "4", "5"]);
        let node = |id: &str| nodes.iter().find(|n| n["id"] == id).unwrap();
        assert_eq!(node("3")["members"], serde_json::json!(["0", "1"]));
        assert_eq!(node("4")["members"], serde_json::json!(["0", "2"]));
        // `parent` is the group that can hold the node in a layout that only nests boxes.
        assert_eq!(node("0")["parent"], "3");
        assert_eq!(node("2")["parent"], serde_json::Value::Null);
        let edges = json["edges"].as_array().unwrap();
        let award = edges.iter().find(|e| e["label"] == ":award").unwrap();
        assert_eq!(award["source"], "0");
        assert_eq!(award["target"], "2");
    }

    #[test]
    fn the_predicate_of_a_triple_box_is_an_edge_inside_it() {
        let json = json_of(&crate::backends::fixtures::nested_triple_diagram());
        let edges = json["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 3);
        assert_eq!(edges[0]["source"], "0");
        assert_eq!(edges[0]["target"], "5");
        let knows = edges.iter().find(|e| e["label"] == ":knows").unwrap();
        assert_eq!(knows["source"], "1");
        assert_eq!(knows["target"], "4");
        assert_eq!(knows["href"], "http://example.org/knows");
        let age = edges.iter().find(|e| e["label"] == ":age").unwrap();
        assert_eq!(age["source"], "2");
        assert_eq!(age["target"], "3");
        assert_eq!(age["href"], serde_json::Value::Null);
    }

    #[test]
    fn connectors_keep_the_boxes_inside_a_group_as_their_ends() {
        let mut diagram = crate::backends::fixtures::nested_triple_diagram();
        diagram.add_connector(crate::model::Connector::new(
            BoxId::new(3),
            BoxId::new(0),
            crate::model::ConnectorKind::Association,
        ));
        let json = json_of(&diagram);
        assert_eq!(json["edges"][1]["source"], "3");
    }

    #[test]
    fn keeps_the_line_style_of_a_box() {
        let mut sheet = crate::style::StyleSheet::new();
        sheet.add_rule(crate::style::StyleRule::new("dashed").with_line_style(LineStyle::Dashed));
        let mut diagram = Diagram::new().with_style_sheet(sheet);
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Cloud, " ").with_stereotype("dashed"));
        assert_eq!(json_of(&diagram)["nodes"][0]["lineStyle"], "dashed");
    }

    #[test]
    fn keeps_the_direction() {
        let diagram = Diagram::new().with_direction(Direction::LeftToRight);
        assert_eq!(json_of(&diagram)["direction"], "LR");
        assert_eq!(json_of(&Diagram::new())["direction"], "TB");
    }

    #[test]
    fn embeddable_json_has_no_markup_characters() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "<a & b>"));
        let json = WebDiagram::from_diagram(&diagram).to_embeddable_json().unwrap();
        assert!(!json.contains('<') && !json.contains('>') && !json.contains('&'));
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["nodes"][0]["label"], "<a & b>");
    }

    #[test]
    fn a_class_box_takes_the_colours_of_the_rule_of_its_stereotype() {
        let mut sheet = crate::style::StyleSheet::new();
        sheet.add_rule(
            crate::style::StyleRule::new("pg_edge")
                .with_background_color(crate::style::Color::LightCoral)
                .with_line_color(crate::style::Color::Red),
        );
        let mut diagram = Diagram::new().with_style_sheet(sheet);
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, "r1 : employer").with_stereotype("pg_edge"));
        let json = json_of(&diagram);
        assert_eq!(json["nodes"][0]["fill"], "lightcoral");
        assert_eq!(json["nodes"][0]["stroke"], "red");
    }

    #[test]
    fn each_line_of_a_compartment_is_a_line_of_the_box() {
        let mut diagram = Diagram::new();
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Class, "r1 : employer")
                .with_compartments(vec!["start: 1984\nend: 1994".to_owned()]),
        );
        let json = json_of(&diagram);
        let lines: Vec<_> = json["nodes"][0]["compartments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["text"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(lines, ["start: 1984", "end: 1994"]);
    }

    #[test]
    fn an_attached_box_has_the_id_of_its_triple_box() {
        let web = WebDiagram::from_diagram(&crate::backends::fixtures::attached_diagram());
        let node = |id: &str| web.nodes.iter().find(|n| n.id == id).unwrap();
        assert_eq!(web.nodes.len(), 7);
        assert_eq!(node("5").attached_to.as_deref(), Some("4"));
        assert_eq!(node("5").parent, None);
        assert_eq!(node("5").shape, "hexagon");
        assert_eq!(node("6").text_color, "white");
        assert_eq!(node("0").attached_to, None);
    }

    #[test]
    fn a_group_has_its_members_and_its_attached_boxes() {
        let web = WebDiagram::from_diagram(&crate::backends::fixtures::group_diagram());
        let node = |id: &str| web.nodes.iter().find(|n| n.id == id).unwrap();
        assert_eq!((node("6").shape, node("6").label.as_str()), ("group", ":g"));
        assert_eq!(node("6").members.as_deref().unwrap(), ["0", "1", "5"]);
        assert_eq!(node("5").parent.as_deref(), Some("6"));
        assert_eq!(node("2").parent.as_deref(), Some("5"));
        assert_eq!(node("7").attached_to.as_deref(), Some("6"));
    }
}

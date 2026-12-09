//! Shared plumbing of the backends that write an interactive HTML page (D3, Cytoscape.js and
//! JointJS). Each page embeds the same JSON view of the [`Diagram`], so the backends differ only
//! in the JavaScript that draws it.

use crate::backends::links::strip_links;
use crate::config::{EdgeShape, Layout, VizConfig};
use crate::model::{ClassSkin, ConnectorKind, Diagram, DiagramBox, Direction, LineType, Shape};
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
    /// `"rectangle"`, `"cloud"` or `"class"`.
    pub shape: &'static str,
    pub href: Option<String>,
    pub compartments: Vec<WebText>,
    pub fill: &'static str,
    pub stroke: &'static str,
    pub stroke_width: u32,
}

#[derive(Debug, Serialize)]
pub(crate) struct WebText {
    pub text: String,
    pub href: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    /// `"association"` or `"generalization"`.
    pub kind: &'static str,
    pub label: Option<String>,
    pub href: Option<String>,
    /// A short text near the target end, for example a cardinality.
    pub decoration: Option<String>,
    pub color: &'static str,
    pub text_color: &'static str,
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
        let nodes = diagram.boxes().map(|b| web_node(b, diagram, skin)).collect();
        let edges = diagram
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
                    .map(|d| strip_links(d).0.trim().to_string())
                    .filter(|d| !d.is_empty());
                WebEdge {
                    id: format!("e{i}"),
                    source: c.source().to_string(),
                    target: c.target().to_string(),
                    kind: match c.kind() {
                        ConnectorKind::Association => "association",
                        ConnectorKind::Generalization => "generalization",
                    },
                    label,
                    href: c.href().map(str::to_string).or(label_href),
                    decoration,
                    color: css_color(c.style().map(|s| s.line_color()).unwrap_or(default_color)),
                    text_color: css_color(c.style().map(|s| s.text_color()).unwrap_or(default_color)),
                    line_style: match c.style().map(|s| s.line_thickness()).unwrap_or_default() {
                        LineStyle::Normal => "normal",
                        LineStyle::Bold => "bold",
                        LineStyle::Dashed => "dashed",
                        LineStyle::Dotted => "dotted",
                    },
                }
            })
            .collect();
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

fn web_node(b: &DiagramBox, diagram: &Diagram, skin: Option<ClassSkin>) -> WebNode {
    let (label, title_href) = strip_links(b.title());
    let href = b.href().map(str::to_string).or(title_href);
    let compartments = b
        .compartments()
        .iter()
        .map(|line| {
            let (text, href) = strip_links(line);
            WebText { text, href }
        })
        .collect();
    let (fill, stroke, stroke_width) = match b.shape() {
        Shape::Class => {
            let skin = skin.unwrap_or_default();
            (skin.background_color, skin.border_color, 1)
        },
        Shape::Rectangle | Shape::Cloud => {
            let rule = b
                .stereotype()
                .and_then(|st| diagram.style_sheet().rules().find(|r| r.name() == st));
            (
                rule.and_then(|r| r.background_color()).unwrap_or(Color::White),
                rule.and_then(|r| r.line_color()).unwrap_or(Color::Black),
                // Style sheets use PlantUML thicknesses, which are too wide for a web page.
                rule.and_then(|r| r.line_thickness()).unwrap_or(1).clamp(1, 3),
            )
        },
    };
    WebNode {
        id: b.id().to_string(),
        label,
        shape: match b.shape() {
            Shape::Rectangle => "rectangle",
            Shape::Cloud => "cloud",
            Shape::Class => "class",
        },
        href,
        compartments,
        fill: css_color(fill),
        stroke: css_color(stroke),
        stroke_width,
    }
}

/// The CSS name of `color`. CSS color names are case insensitive, so this is the lowercase
/// version of [`Color::name`].
fn css_color(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Black => "black",
        Color::Cyan => "cyan",
        Color::Gray => "gray",
        Color::Red => "red",
        Color::Green => "green",
        Color::Blue => "blue",
        Color::Yellow => "yellow",
        Color::LightBlue => "lightblue",
        Color::LightGreen => "lightgreen",
        Color::LightCoral => "lightcoral",
    }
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
// The size of the box of a node, from its texts.
function nodeSize(node) {
  if (node.shape === "class") {
    const widths = [textWidth(node.label, BOLD_FONT)].concat(node.compartments.map(c => textWidth(c.text)));
    return {
      width: Math.max(80, Math.max(...widths) + 2 * PADDING),
      height: LINE_HEIGHT * (1 + node.compartments.length) + 2 * PADDING + (node.compartments.length > 0 ? PADDING : 0)
    };
  }
  const width = Math.max(40, textWidth(node.label) + 2 * PADDING);
  const height = LINE_HEIGHT + 2 * PADDING;
  return node.shape === "cloud" ? { width: width * 1.3, height: height * 1.4 } : { width: width, height: height };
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
// Adds `text` to the help line of the page.
function note(text) {
  const help = document.getElementById("help");
  if (help) { help.textContent += " " + text; }
}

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
  nodes.forEach(n => dot.push(`${quote(n.id)} [width=${inches(n.width)}, height=${inches(n.height)}${n.shape === "cloud" ? ", shape=ellipse" : ""}];`));
  links.forEach(l => {
    const attrs = ["id=" + quote(l.id)];
    if (l.label) { attrs.push(labelAttr + "=" + quote(l.label)); }
    if (l.decoration) { attrs.push("headlabel=" + quote(l.decoration)); }
    dot.push(`${quote(l.source)} -> ${quote(l.target)} [${attrs.join(", ")}];`);
  });
  dot.push("}");
  const result = JSON.parse(graphviz.layout(dot.join("\n"), "json", options.graphvizEngine));
  // Graphviz puts y = 0 at the bottom, SVG at the top.
  const top = Number(result.bb.split(",")[3]);
  const point = (x, y) => ({ x: Number(x), y: top - Number(y) });
  const pointOf = text => text ? point(...text.split(",")) : null;
  const positions = new Map();
  (result.objects || []).forEach(o => { if (o.pos) { positions.set(o.name, pointOf(o.pos)); } });
  const routes = new Map();
  (result.edges || []).forEach(e => {
    if (!e.id || !e.pos) { return; }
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
  if (nodes.some(n => !positions.has(n.id))) { throw new Error("Graphviz did not place every box"); }
  return { positions: positions, routes: routes };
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
                .with_compartments(vec!["[[http://schema.org/name schema:name]] : xsd:string".to_string()]),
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
}

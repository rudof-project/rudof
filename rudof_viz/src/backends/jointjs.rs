//! Renders a [`Diagram`] as a standalone HTML page that draws it with [JointJS](https://www.jointjs.com).
//! The user can drag the boxes, zoom and pan. The page loads JointJS from a CDN.

use crate::backends::web::{PageSpec, write_page};
use crate::model::Diagram;
use crate::render::{DiagramRenderer, RenderError};
use std::io::Write;

/// The JointJS script that the page loads by default.
pub const JOINTJS_SCRIPT_URL: &str = "https://cdn.jsdelivr.net/npm/@joint/core@4.0.4/dist/joint.min.js";

/// Renders a [`Diagram`] as an interactive HTML page that uses JointJS.
#[derive(Debug, Clone)]
pub struct JointJsBackend {
    script_url: String,
}

impl JointJsBackend {
    /// Creates a backend whose pages load JointJS from `script_url`, for example a local copy.
    pub fn new(script_url: impl Into<String>) -> Self {
        JointJsBackend {
            script_url: script_url.into(),
        }
    }

    /// The URL the pages load JointJS from.
    pub fn script_url(&self) -> &str {
        &self.script_url
    }
}

impl Default for JointJsBackend {
    fn default() -> Self {
        JointJsBackend::new(JOINTJS_SCRIPT_URL)
    }
}

impl DiagramRenderer for JointJsBackend {
    fn render<W: Write>(&self, diagram: &Diagram, writer: &mut W) -> Result<(), RenderError> {
        let spec = PageSpec {
            library: "JointJS",
            script_urls: &[&self.script_url],
            style: ".joint-element { cursor: grab; }",
            script: SCRIPT,
            options: None,
        };
        write_page(diagram, &spec, writer)
    }
}

// JointJS has no automatic layout in its core library, so the page starts from the shared
// layered layout. Connectors keep their bends when the user moves a box.
const SCRIPT: &str = r##"const FONT_FAMILY = "Helvetica, Arial, sans-serif";
const graph = new joint.dia.Graph({}, { cellNamespace: joint.shapes });
const paper = new joint.dia.Paper({
  el: document.getElementById("diagram"),
  model: graph,
  cellViewNamespace: joint.shapes,
  width: "100%",
  height: "100%",
  gridSize: 1,
  async: false,
  interactive: { linkMove: false, labelMove: false, vertexAdd: false },
  background: { color: "white" },
  defaultConnectionPoint: { name: "boundary" }
});

function textAttrs(text, extra) {
  return Object.assign({ text: text, fontSize: FONT_SIZE, fontFamily: FONT_FAMILY, fill: "black" }, extra || {});
}
function makeElement(n, position) {
  const size = nodeSize(n);
  const box = { fill: n.fill, stroke: n.stroke, strokeWidth: n.strokeWidth };
  const common = { position: { x: position.x - size.width / 2, y: position.y - size.height / 2 }, size: size, href: n.href };
  if (n.shape === "class") {
    const header = LINE_HEIGHT + 2 * PADDING;
    return new joint.shapes.standard.HeaderedRectangle(Object.assign(common, {
      attrs: {
        root: { title: n.href || n.label },
        body: box,
        header: Object.assign({ height: header }, box),
        headerText: textAttrs(n.label, { fontWeight: "bold", y: header / 2 }),
        bodyText: textAttrs(n.compartments.map(c => c.text).join("\n"), {
          x: PADDING, y: header + PADDING / 2, textAnchor: "start", textVerticalAnchor: "top", lineHeight: LINE_HEIGHT
        })
      }
    }));
  }
  const Shape = n.shape === "cloud" ? joint.shapes.standard.Ellipse : joint.shapes.standard.Rectangle;
  return new Shape(Object.assign(common, {
    attrs: {
      root: { title: n.href || n.label },
      body: Object.assign(n.shape === "cloud" ? {} : { rx: 4, ry: 4 }, box),
      label: textAttrs(n.label)
    }
  }));
}
function labelAttrs(text, color) {
  return {
    text: { text: text, fill: color, fontSize: 11, fontFamily: FONT_FAMILY },
    rect: { fill: "white", opacity: 0.8 }
  };
}

const positions = layeredLayout(diagram.nodes, diagram.edges, diagram.direction);
const elements = new Map();
diagram.nodes.forEach(n => elements.set(n.id, makeElement(n, positions.get(n.id))));
graph.addCells(Array.from(elements.values()));

const links = diagram.edges.filter(e => elements.has(e.source) && elements.has(e.target));
const pairs = new Map();
links.forEach(e => {
  const key = [e.source, e.target].sort().join(" ");
  if (!pairs.has(key)) { pairs.set(key, []); }
  pairs.get(key).push(e);
});
const linkCells = [];
pairs.forEach(group => group.forEach((e, i) => {
  const labels = [];
  if (e.label) { labels.push({ position: { distance: 0.5 }, attrs: labelAttrs(e.label, e.textColor) }); }
  if (e.decoration) { labels.push({ position: { distance: -24, offset: -10 }, attrs: labelAttrs(e.decoration, e.textColor) }); }
  linkCells.push(new joint.shapes.standard.Link({
    source: { id: elements.get(e.source).id },
    target: { id: elements.get(e.target).id },
    href: e.href,
    loopIndex: i,
    bend: (i - (group.length - 1) / 2) * 40 * (e.source < e.target ? 1 : -1),
    labels: labels,
    attrs: {
      line: {
        stroke: e.color,
        strokeWidth: lineWidth(e.lineStyle),
        strokeDasharray: dashArray(e.lineStyle) || "none",
        targetMarker: {
          type: "path",
          d: "M 10 -5 0 0 10 5 z",
          fill: e.kind === "generalization" ? "white" : e.color,
          stroke: e.color
        }
      }
    }
  }));
}));

// Places the bends of a connector: a loop for a box connected to itself, and a curve when
// several connectors join the same boxes.
function route(link) {
  const s = link.getSourceElement(), t = link.getTargetElement();
  if (!s || !t) { return; }
  if (s === t) {
    const b = s.getBBox(), k = 30 + 15 * link.get("loopIndex");
    link.vertices([{ x: b.x + b.width * 0.75, y: b.y - k }, { x: b.x + b.width + k, y: b.y + b.height * 0.25 }]);
    link.connector("smooth");
    return;
  }
  const bend = link.get("bend");
  if (bend === 0) { return; }
  const a = s.getBBox().center(), c = t.getBBox().center();
  const dx = c.x - a.x, dy = c.y - a.y, len = Math.hypot(dx, dy) || 1;
  link.vertices([{ x: (a.x + c.x) / 2 - dy / len * bend, y: (a.y + c.y) / 2 + dx / len * bend }]);
  link.connector("smooth");
}
graph.addCells(linkCells);
linkCells.forEach(route);
graph.on("change:position", cell => {
  if (cell.isElement()) { graph.getConnectedLinks(cell).forEach(route); }
});

paper.on("cell:pointerdblclick", view => openLink(view.model.get("href")));
function zoomAt(event, x, y, delta) {
  event.preventDefault();
  const scale = Math.max(0.05, Math.min(8, paper.scale().sx * (delta > 0 ? 1.1 : 1 / 1.1)));
  paper.scaleUniformAtPoint(scale, { x: x, y: y });
}
paper.on("blank:mousewheel", zoomAt);
paper.on("cell:mousewheel", (view, event, x, y, delta) => zoomAt(event, x, y, delta));
let pan = null;
paper.on("blank:pointerdown", event => {
  const t = paper.translate();
  pan = { x: event.clientX, y: event.clientY, tx: t.tx, ty: t.ty };
});
paper.on("blank:pointermove", event => {
  if (pan) { paper.translate(pan.tx + event.clientX - pan.x, pan.ty + event.clientY - pan.y); }
});
paper.on("blank:pointerup", () => { pan = null; });
if (diagram.nodes.length > 0) {
  paper.transformToFitContent({ padding: 30, maxScale: 2, horizontalAlign: "middle", verticalAlign: "middle" });
}"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::web::test_support::{check_page, sample_diagram};

    fn render_to_string(backend: &JointJsBackend, diagram: &Diagram) -> String {
        let mut out = Vec::new();
        backend.render(diagram, &mut out).expect("render should succeed");
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn writes_a_standalone_page_that_loads_the_library() {
        let html = render_to_string(&JointJsBackend::default(), &sample_diagram());
        check_page(&html, JOINTJS_SCRIPT_URL);
    }

    #[test]
    fn loads_the_library_from_a_custom_url() {
        let backend = JointJsBackend::new("lib/jointjs.js");
        let html = render_to_string(&backend, &sample_diagram());
        check_page(&html, "lib/jointjs.js");
    }

    #[test]
    fn embeds_the_whole_diagram() {
        let html = render_to_string(&JointJsBackend::default(), &sample_diagram());
        let json = check_page(&html, JOINTJS_SCRIPT_URL);
        assert_eq!(json["nodes"].as_array().unwrap().len(), 4);
        assert_eq!(json["edges"].as_array().unwrap().len(), 3);
        assert_eq!(json["nodes"][3]["label"], "</script><script>alert(1)</script>");
    }

    #[test]
    fn renders_an_empty_diagram() {
        let html = render_to_string(&JointJsBackend::default(), &Diagram::new());
        let json = check_page(&html, JOINTJS_SCRIPT_URL);
        assert!(json["nodes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn draws_the_diagram_with_the_library() {
        let html = render_to_string(&JointJsBackend::default(), &sample_diagram());
        assert!(html.contains("new joint.dia.Paper("), "missing new joint.dia.Paper(");
        assert!(html.contains("new joint.dia.Graph("), "missing new joint.dia.Graph(");
        assert!(
            html.contains("joint.shapes.standard.Link"),
            "missing joint.shapes.standard.Link"
        );
    }
}

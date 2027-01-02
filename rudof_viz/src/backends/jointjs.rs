//! Renders a [`Diagram`] as a standalone HTML page that draws it with [JointJS](https://www.jointjs.com).
//! The user can drag the boxes, zoom and pan. The page loads JointJS from a CDN.

use crate::backends::web::{GRAPHVIZ_SCRIPT_URL, PageOptions, PageSpec, embeddable_json, write_page};
use crate::config::VizConfig;
use crate::model::Diagram;
use crate::render::{DiagramRenderer, RenderError};
use std::io::Write;

/// The JointJS script that the page loads by default.
pub const JOINTJS_SCRIPT_URL: &str = "https://cdn.jsdelivr.net/npm/@joint/core@4.0.4/dist/joint.min.js";

/// Renders a [`Diagram`] as an interactive HTML page that uses JointJS.
#[derive(Debug, Clone)]
pub struct JointJsBackend {
    script_url: String,
    graphviz_url: String,
    config: VizConfig,
}

impl JointJsBackend {
    /// Creates a backend whose pages load JointJS from `script_url`, for example a local copy.
    pub fn new(script_url: impl Into<String>) -> Self {
        JointJsBackend {
            script_url: script_url.into(),
            graphviz_url: GRAPHVIZ_SCRIPT_URL.to_owned(),
            config: VizConfig::default(),
        }
    }

    /// Sets how the pages place the boxes and draw the connectors.
    #[must_use]
    pub fn with_config(mut self, config: VizConfig) -> Self {
        self.config = config;
        self
    }

    /// Sets the URL of the Graphviz module that a page with a Graphviz layout loads, for
    /// example a local copy of `@hpcc-js/wasm-graphviz`.
    #[must_use]
    pub fn with_graphviz_url(mut self, graphviz_url: impl Into<String>) -> Self {
        self.graphviz_url = graphviz_url.into();
        self
    }

    /// The URL a page with a Graphviz layout loads Graphviz from.
    pub fn graphviz_url(&self) -> &str {
        &self.graphviz_url
    }

    /// The settings of the pages.
    pub fn config(&self) -> &VizConfig {
        &self.config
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
            options: embeddable_json(&PageOptions::new(&self.config, diagram, &self.graphviz_url))?,
        };
        write_page(diagram, &spec, writer)
    }
}

// JointJS has no automatic layout in its core library. With a Graphviz layout, the page places
// the boxes where Graphviz puts them, and a connector follows its Graphviz route while both of
// its boxes stay there. Otherwise, the page starts from the shared layered layout.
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
  interactive: view => ({ elementMove: !view.model.get("attached"), linkMove: false, labelMove: false, vertexAdd: false }),
  background: { color: "white" },
  defaultConnectionPoint: { name: "boundary" }
});

function textAttrs(text, extra) {
  return Object.assign({ text: text, fontSize: FONT_SIZE, fontFamily: FONT_FAMILY, fill: "black" }, extra || {});
}
function makeElement(n, position) {
  const size = nodeSize(n);
  const box = { fill: n.fill, stroke: n.stroke, strokeWidth: n.strokeWidth, strokeDasharray: dashArray(n.lineStyle) || "none" };
  if (isGroup(n)) {
    // fitGroups sets the place and the size of a triple box from its members. The fill is
    // translucent, so two triple boxes that share a box show where they overlap.
    const radius = n.outline === "cloud" ? 24 : 10;
    return new joint.shapes.standard.Rectangle({
      position: { x: position.x, y: position.y },
      size: { width: 1, height: 1 },
      href: null,
      attrs: { root: { title: n.label }, body: Object.assign({ rx: radius, ry: radius, fillOpacity: 0.6 }, box), label: { text: "" } }
    });
  }
  const common = { position: { x: position.x - size.width / 2, y: position.y - size.height / 2 }, size: size, href: n.href };
  if (isClass(n)) {
    const header = n.shape === "class" ? LINE_HEIGHT + 2 * PADDING : 0;
    const bodyTop = header + (header > 0 ? PADDING / 2 : PADDING);
    // The colors of the parts of the text, and the lines between the compartments
    const annotations = [];
    let offset = 0;
    n.compartments.forEach(c => {
      let start = offset;
      (c.spans || []).forEach(s => {
        if (s.color) { annotations.push({ start: start, end: start + s.text.length, attrs: { fill: s.color } }); }
        start += s.text.length;
      });
      offset += c.text.length + 1;
    });
    const separators = n.compartments.map((c, i) => c.separator ? `M0,${bodyTop + LINE_HEIGHT * i - 3}H${size.width}` : "").join("");
    return new joint.shapes.standard.HeaderedRectangle(Object.assign(common, {
      markup: [
        { tagName: "rect", selector: "body" }, { tagName: "rect", selector: "header" },
        { tagName: "path", selector: "separators" },
        { tagName: "text", selector: "headerText" }, { tagName: "text", selector: "bodyText" }
      ],
      attrs: {
        root: { title: n.href || n.label },
        body: box,
        header: Object.assign({ height: header }, box, header > 0 ? {} : { stroke: "none" }),
        separators: { d: separators || "M0,0", stroke: n.stroke, strokeWidth: n.strokeWidth, fill: "none" },
        headerText: textAttrs(header > 0 ? n.label : "", { fontWeight: "bold", y: header / 2 }),
        bodyText: textAttrs(n.compartments.map(c => c.text).join("\n"), {
          annotations: annotations, x: PADDING, y: bodyTop, textAnchor: "start", textVerticalAnchor: "top", lineHeight: LINE_HEIGHT
        })
      }
    }));
  }
  if (n.shape === "hexagon" || n.shape === "barrel") {
    return new joint.shapes.standard.Path(Object.assign(common, {
      attrs: {
        root: { title: n.label },
        body: Object.assign({ d: outlinePath(n.shape, size.width, size.height, size.width / 2, size.height / 2) }, box),
        label: textAttrs(n.label, { fill: n.textColor })
      }
    }));
  }
  if (n.shape === "text") { Object.assign(box, { fill: "transparent", stroke: "none" }); }
  const round = n.shape === "cloud" || n.shape === "ellipse";
  const radius = n.shape === "rounded" ? 10 : 4;
  const Shape = round ? joint.shapes.standard.Ellipse : joint.shapes.standard.Rectangle;
  return new Shape(Object.assign(common, {
    attrs: {
      root: { title: n.href || n.label },
      body: Object.assign(round ? {} : { rx: radius, ry: radius }, box),
      label: textAttrs(n.label, { fill: n.textColor })
    }
  }));
}
function labelAttrs(text, color) {
  return {
    text: { text: text, fill: color, fontSize: 11, fontFamily: FONT_FAMILY },
    rect: { fill: "white", opacity: 0.8 }
  };
}

(async function () {
const nodeIds = new Set(diagram.nodes.map(n => n.id));
const links = diagram.edges.filter(e => nodeIds.has(e.source) && nodeIds.has(e.target)).map(e => Object.assign({}, e));
assignBends(links);
const info = groupInfo(diagram.nodes);
const placed = await placeWithGraphviz(diagram.nodes.map(n => Object.assign({}, n, nodeSize(n))), links);
const positions = placed
  ? placed.positions
  : startLayout(diagram.nodes, info, diagram.edges);
if (!placed) { separateGroups(diagram.nodes, info, positions); }
const nodeOf = new Map(diagram.nodes.map(n => [n.id, n]));
const elements = new Map();
diagram.nodes.forEach(n => {
  const element = makeElement(n, positions.get(n.id) || { x: 0, y: 0 });
  element.set({ home: placed && isFree(n) ? element.position() : null, rudofId: n.id, attached: Boolean(n.attachedTo) });
  elements.set(n.id, element);
});
// The outermost triple boxes first, so the boxes inside them are drawn on top. JointJS can embed
// an element in one parent only, and a box can be in several triple boxes, so the page moves
// the members of a triple box itself.
const groupElements = info.groups.slice().reverse().map(id => elements.get(id));
graph.addCells(groupElements.concat(diagram.nodes.filter(n => !isGroup(n)).map(n => elements.get(n.id))));
// Fits the triple boxes around their members, from the innermost to the outermost.
function fitGroups() {
  const box = id => {
    const b = elements.get(id).getBBox();
    return { x: b.x + b.width / 2, y: b.y + b.height / 2, width: b.width, height: b.height };
  };
  info.groups.forEach(id => {
    const b = enclose(info.members.get(id).map(box), paddingOf(nodeOf.get(id)));
    elements.get(id).set({
      position: { x: b.x - b.width / 2, y: b.y - b.height / 2 },
      size: { width: b.width, height: b.height }
    }, { fitting: true });
  });
  placeAttached(info, links, box).forEach((p, id) => {
    const size = elements.get(id).size();
    elements.get(id).position(p.x - size.width / 2, p.y - size.height / 2, { fitting: true });
  });
}
fitGroups();
groupElements.forEach(g => g.set("home", placed ? g.position() : null));

const curved = options.edges === "curved" || options.edges === "spline";
const linkCells = links.map(e => {
  const labels = [];
  if (e.label) { labels.push({ position: { distance: 0.5 }, attrs: labelAttrs(e.label, e.textColor) }); }
  if (e.decoration) { labels.push({ position: { distance: -24, offset: -10 }, attrs: labelAttrs(e.decoration, e.textColor) }); }
  return new joint.shapes.standard.Link({
    source: { id: elements.get(e.source).id },
    target: { id: elements.get(e.target).id },
    href: e.href,
    loopIndex: e.index,
    bend: e.bend,
    route: placed ? placed.routes.get(e.id) || null : null,
    labels: labels,
    attrs: {
      line: {
        stroke: e.color,
        strokeWidth: lineWidth(e.lineStyle),
        strokeDasharray: dashArray(e.lineStyle) || "none",
        targetMarker: {
          type: "path",
          d: e.kind === "line" ? "M 0 0" : "M 10 -5 0 0 10 5 z",
          fill: e.kind === "generalization" ? "white" : e.color,
          stroke: e.color
        }
      }
    }
  });
});

function atHome(element) {
  const home = element.get("home"), p = element.position();
  return home !== null && Math.abs(p.x - home.x) < 1 && Math.abs(p.y - home.y) < 1;
}
// Places the bends of a connector: a loop for a box connected to itself, the Graphviz route,
// or a curve when the connector is curved or several connectors join the same boxes.
function route(link) {
  const s = link.getSourceElement(), t = link.getTargetElement();
  if (!s || !t) { return; }
  if (s === t) {
    const b = s.getBBox(), k = 30 + 15 * link.get("loopIndex");
    link.vertices([{ x: b.x + b.width * 0.75, y: b.y - k }, { x: b.x + b.width + k, y: b.y + b.height * 0.25 }]);
    link.router("normal");
    link.connector("smooth");
    return;
  }
  const graphvizRoute = link.get("route");
  if (graphvizRoute && atHome(s) && atHome(t)) {
    // The ends and the bends of the Graphviz route. A curve of one piece has no bends, so it
    // bends at its middle.
    const end = (element, p) => {
      const c = element.getBBox().center();
      return { id: element.id, anchor: { name: "center", args: { dx: p.x - c.x, dy: p.y - c.y } }, connectionPoint: { name: "anchor" } };
    };
    link.source(end(s, graphvizRoute.tail));
    link.target(end(t, graphvizRoute.head));
    link.vertices(curved && graphvizRoute.bends.length === 0
      ? [middleOfCurve(graphvizRoute.points)].filter(p => p)
      : graphvizRoute.bends);
    link.router("normal");
    link.connector(curved ? "smooth" : "normal");
    return;
  }
  link.source({ id: s.id });
  link.target({ id: t.id });
  link.router(options.edges === "orthogonal" ? "orthogonal" : "normal");
  const bend = link.get("bend");
  if (bend === 0 || options.edges === "orthogonal") {
    link.vertices([]);
    link.connector("normal");
    return;
  }
  const a = s.getBBox().center(), c = t.getBBox().center();
  const dx = c.x - a.x, dy = c.y - a.y, len = Math.hypot(dx, dy) || 1;
  link.vertices([{ x: (a.x + c.x) / 2 - dy / len * bend, y: (a.y + c.y) / 2 + dx / len * bend }]);
  link.connector("smooth");
}
graph.addCells(linkCells);
linkCells.forEach(route);
const groupIds = new Set(info.groups);
const idOf = new Map([...elements].map(([id, element]) => [element.id, id]));
graph.on("change:position change:size", (cell, value, opt) => {
  if (!cell.isElement()) { return; }
  graph.getConnectedLinks(cell).forEach(route);
  if (opt && opt.fitting) { return; }
  const id = idOf.get(cell.id);
  if (groupIds.has(id) && cell.hasChanged("position")) {
    // Dragging a triple box moves every box inside it.
    const before = cell.previous("position"), now = cell.position();
    const dx = now.x - before.x, dy = now.y - before.y;
    info.leaves(id).forEach(leaf => elements.get(leaf).translate(dx, dy, { withGroup: true }));
  }
  // A box that moves makes the triple boxes around it fit again, once for a whole triple box.
  if (!(opt && opt.withGroup)) { fitGroups(); }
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
}
})().catch(error => console.error("rudof: could not draw the diagram", error));"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::web::GRAPHVIZ_SCRIPT_URL;
    use crate::backends::web::test_support::{check_page, embedded_options, sample_diagram};
    use crate::config::{EdgeShape, Layout, VizConfig};
    use crate::model::{Direction, LineType};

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

    #[test]
    fn the_default_page_uses_the_force_layout_and_does_not_load_graphviz() {
        let html = render_to_string(&JointJsBackend::default(), &sample_diagram());
        let options = embedded_options(&html);
        assert_eq!(options["layout"], "force");
        assert!(options["graphvizEngine"].is_null());
        assert_eq!(options["edges"], "straight");
        assert_eq!(options["direction"], "TB");
        assert_eq!(options["spacing"], 40);
        assert!(options.get("physics").is_none(), "physics is a setting of D3 only");
        assert!(!html.contains(GRAPHVIZ_SCRIPT_URL), "the force layout loads Graphviz");
    }

    #[test]
    fn a_graphviz_layout_places_the_boxes_with_graphviz() {
        for (layout, engine) in [
            (Layout::Layered, "dot"),
            (Layout::Circular, "circo"),
            (Layout::Radial, "twopi"),
        ] {
            let config = VizConfig {
                layout,
                ..VizConfig::default()
            };
            let html = render_to_string(&JointJsBackend::default().with_config(config), &sample_diagram());
            let options = embedded_options(&html);
            assert_eq!(options["graphvizEngine"], engine, "{layout:?}");
            assert_eq!(options["graphvizUrl"], GRAPHVIZ_SCRIPT_URL, "{layout:?}");
            assert_eq!(options["edges"], "spline", "{layout:?}");
            assert!(html.contains("graphvizLayout("), "the page doesn't run Graphviz");
        }
    }

    #[test]
    fn explicit_settings_win_over_the_hints_of_the_diagram() {
        let config = VizConfig {
            layout: Layout::Layered,
            edges: Some(EdgeShape::Orthogonal),
            direction: Some(Direction::LeftToRight),
            spacing: Some(25),
            ..VizConfig::default()
        };
        let diagram = sample_diagram()
            .with_direction(Direction::TopToBottom)
            .with_line_type(LineType::Polyline);
        let html = render_to_string(&JointJsBackend::default().with_config(config), &diagram);
        let options = embedded_options(&html);
        assert_eq!(options["layout"], "layered");
        assert_eq!(options["edges"], "orthogonal");
        assert_eq!(options["direction"], "LR");
        assert_eq!(options["spacing"], 25);
    }

    #[test]
    fn the_hints_of_the_diagram_apply_when_the_config_does_not_set_them() {
        let diagram = sample_diagram()
            .with_direction(Direction::LeftToRight)
            .with_line_type(LineType::Orthogonal);
        let html = render_to_string(&JointJsBackend::default(), &diagram);
        let options = embedded_options(&html);
        assert_eq!(options["direction"], "LR");
        assert_eq!(options["edges"], "orthogonal");
    }

    #[test]
    fn loads_graphviz_from_a_custom_url() {
        let config = VizConfig {
            layout: Layout::Radial,
            ..VizConfig::default()
        };
        let backend = JointJsBackend::default()
            .with_config(config)
            .with_graphviz_url("lib/graphviz.js");
        let html = render_to_string(&backend, &sample_diagram());
        assert_eq!(embedded_options(&html)["graphvizUrl"], "lib/graphviz.js");
    }
}

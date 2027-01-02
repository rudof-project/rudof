//! Renders a [`Diagram`] as a standalone HTML page that draws it with [Cytoscape.js](https://js.cytoscape.org).
//! The user can drag the boxes, zoom and pan. The page loads Cytoscape.js from a CDN.

use crate::backends::web::{GRAPHVIZ_SCRIPT_URL, PageOptions, PageSpec, embeddable_json, write_page};
use crate::config::VizConfig;
use crate::model::Diagram;
use crate::render::{DiagramRenderer, RenderError};
use std::io::Write;

/// The Cytoscape.js script that the page loads by default.
pub const CYTOSCAPE_SCRIPT_URL: &str = "https://cdn.jsdelivr.net/npm/cytoscape@3.30.2/dist/cytoscape.min.js";

/// Renders a [`Diagram`] as an interactive HTML page that uses Cytoscape.js.
#[derive(Debug, Clone)]
pub struct CytoscapeBackend {
    script_url: String,
    graphviz_url: String,
    config: VizConfig,
}

impl CytoscapeBackend {
    /// Creates a backend whose pages load Cytoscape.js from `script_url`, for example a local copy.
    pub fn new(script_url: impl Into<String>) -> Self {
        CytoscapeBackend {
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

    /// The URL the pages load Cytoscape.js from.
    pub fn script_url(&self) -> &str {
        &self.script_url
    }
}

impl Default for CytoscapeBackend {
    fn default() -> Self {
        CytoscapeBackend::new(CYTOSCAPE_SCRIPT_URL)
    }
}

impl DiagramRenderer for CytoscapeBackend {
    fn render<W: Write>(&self, diagram: &Diagram, writer: &mut W) -> Result<(), RenderError> {
        let spec = PageSpec {
            library: "Cytoscape.js",
            script_urls: &[&self.script_url],
            style: "",
            script: SCRIPT,
            options: embeddable_json(&PageOptions::new(&self.config, diagram, &self.graphviz_url))?,
        };
        write_page(diagram, &spec, writer)
    }
}

// Cytoscape.js draws on a canvas, so a box has one label: the title, then the compartments.
// With a Graphviz layout, a connector follows its Graphviz route while both of its boxes stay
// where Graphviz put them. Cytoscape.js keeps the bends relative to the boxes.
const SCRIPT: &str = r##"function nodeText(n) {
  if (isGroup(n)) { return ""; }
  return (n.shape === "untitled" ? [] : [n.label]).concat(n.compartments.map(c => c.text)).join("\n");
}
function cytoscapeLineStyle(lineStyle) {
  return lineStyle === "dashed" || lineStyle === "dotted" ? lineStyle : "solid";
}
// The position of `p` along the line from `s` to `t` (weight), and its distance from that line,
// as Cytoscape.js wants the bends of an edge.
function relative(p, s, t) {
  const dx = t.x - s.x, dy = t.y - s.y, len2 = dx * dx + dy * dy || 1;
  return {
    weight: ((p.x - s.x) * dx + (p.y - s.y) * dy) / len2,
    distance: ((p.y - s.y) * dx - (p.x - s.x) * dy) / Math.sqrt(len2)
  };
}
// The curve style of the edges without a Graphviz route.
const freeStyle = {
  straight: { "curve-style": "bezier" },
  polyline: { "curve-style": "bezier" },
  curved: { "curve-style": "unbundled-bezier", "control-point-distances": "data(bend)", "control-point-weights": 0.5 },
  spline: { "curve-style": "unbundled-bezier", "control-point-distances": "data(bend)", "control-point-weights": 0.5 },
  orthogonal: { "curve-style": "taxi", "taxi-direction": options.direction === "LR" ? "horizontal" : "vertical", "taxi-turn": "50%" }
}[options.edges];

(async function () {
  const nodes = diagram.nodes.map(n => Object.assign({}, n, nodeSize(n)));
  const byId = new Map(nodes.map(n => [n.id, n]));
  const links = diagram.edges.filter(e => byId.has(e.source) && byId.has(e.target)).map(e => Object.assign({}, e));
  assignBends(links);
  // A triple box is a node behind its members. The page fits it around them, and moves them with it.
  // Compound nodes cannot overlap, and two triple boxes overlap when they share a box.
  const info = groupInfo(nodes);
  const placed = await placeWithGraphviz(nodes, links);
  const start = placed
    ? placed.positions
    : startLayout(nodes, info, diagram.edges);

  // The style of an edge that follows its Graphviz route: its bends relative to the centers of
  // its boxes, and its ends on the borders of the boxes.
  function routeStyle(l) {
    const route = placed && placed.routes.get(l.id);
    if (!route || l.source === l.target) { return null; }
    const s = start.get(l.source), t = start.get(l.target);
    if (!s || !t) { return null; }
    const curved = options.edges === "curved" || options.edges === "spline";
    // A curve of one piece has no bends, so it bends at its middle. Cytoscape.js hides the label
    // of a round segment without a turn, so the bends on the straight line go.
    const points = curved && route.bends.length === 0 ? [middleOfCurve(route.points)].filter(p => p) : route.bends;
    const rel = points.map(p => relative(p, s, t)).filter(r => Math.abs(r.distance) >= 1);
    const ends = {
      "source-endpoint": `${route.tail.x - s.x}px ${route.tail.y - s.y}px`,
      "target-endpoint": `${route.head.x - t.x}px ${route.head.y - t.y}px`
    };
    if (rel.length === 0) { return Object.assign(ends, { "curve-style": "straight" }); }
    return Object.assign(ends, {
      "curve-style": curved ? "round-segments" : "segments",
      "segment-weights": rel.map(r => r.weight),
      "segment-distances": rel.map(r => r.distance),
      "segment-radius": 40,
      "edge-distances": "node-position"
    });
  }
  const routeStyles = new Map(links.map(l => [l.id, routeStyle(l)]).filter(([, style]) => style));
  // A loop must reach out of its box, or Cytoscape.js can't draw it.
  function loopSize(id) {
    const n = byId.get(id);
    return Math.max(n.width, n.height) / 2 + 30;
  }
  const elements = nodes.map(n => {
    const data = {
      id: n.id, text: nodeText(n), href: n.href, fill: n.fill, stroke: n.stroke, textColor: n.textColor, strokeWidth: n.strokeWidth,
      borderStyle: cytoscapeLineStyle(n.lineStyle), width: n.width, height: n.height,
      home: placed && isFree(n) ? start.get(n.id) : null
    };
    const classes = isGroup(n) ? "triple " + n.outline : n.attachedTo ? n.shape + " attached" : n.shape;
    const element = { group: "nodes", grabbable: true, classes: classes, data: data };
    if (n.attachedTo) { element.grabbable = false; }
    element.position = Object.assign({ x: 0, y: 0 }, start.get(n.id));
    return element;
  }).concat(links.map(l => ({
    group: "edges",
    classes: l.kind,
    data: {
      id: l.id, source: l.source, target: l.target, label: l.label || "", decoration: l.decoration || "", href: l.href,
      color: l.color, textColor: l.textColor, lineStyle: cytoscapeLineStyle(l.lineStyle), width: lineWidth(l.lineStyle),
      loopSize: loopSize(l.source), bend: l.bend
    }
  }))).concat(placed ? [] : leafEdges(links, info).filter(l => l.source !== l.target).map(l => ({
    // The force layout places boxes only, so these hidden edges pull the boxes inside triple boxes.
    group: "edges", classes: "proxy", data: {
      id: "proxy-" + l.id, source: l.source, target: l.target, label: "", decoration: "", color: "white",
      textColor: "white", lineStyle: "solid", width: 1, loopSize: 0, bend: 0
    }
  })));

  const cy = cytoscape({
    container: document.getElementById("diagram"),
    elements: elements,
    minZoom: 0.05,
    maxZoom: 8,
    style: [
      {
        selector: "node",
        style: {
          "shape": "round-rectangle",
          "width": "data(width)",
          "height": "data(height)",
          "background-color": "data(fill)",
          "border-color": "data(stroke)",
          "border-width": "data(strokeWidth)",
          "border-style": "data(borderStyle)",
          "label": "data(text)",
          "text-wrap": "wrap",
          "text-valign": "center",
          "text-halign": "center",
          "font-family": "Helvetica, Arial, sans-serif",
          "font-size": FONT_SIZE,
          "line-height": LINE_HEIGHT / FONT_SIZE,
          "color": "data(textColor)"
        }
      },
      { selector: "node.class, node.untitled", style: { "shape": "rectangle", "text-justification": "left" } },
      { selector: "node.cloud, node.ellipse", style: { "shape": "ellipse" } },
      { selector: "node.hexagon", style: { "shape": "hexagon" } },
      { selector: "node.barrel", style: { "shape": "barrel" } },
      { selector: "node.text", style: { "background-opacity": 0, "border-width": 0 } },
      // Triple boxes are behind the edges, and the edges are behind the other boxes.
      { selector: "node, edge", style: { "z-index-compare": "manual", "z-index": 3 } },
      { selector: "edge", style: { "z-index": 2 } },
      { selector: "node.triple", style: { "shape": "round-rectangle", "label": "", "background-opacity": 0.6, "z-index": 1 } },
      { selector: "node.triple.cloud", style: { "corner-radius": 24 } },
      { selector: "node.attached", style: { "z-index": 4 } },
      { selector: "edge.proxy", style: { "opacity": 0, "events": "no" } },
      { selector: "node:selected", style: { "border-color": "#0645ad", "border-width": 3 } },
      {
        selector: "edge",
        style: Object.assign({
          "width": "data(width)",
          "line-color": "data(color)",
          "line-style": "data(lineStyle)",
          "target-arrow-shape": "triangle",
          "target-arrow-color": "data(color)",
          "label": "data(label)",
          "target-label": "data(decoration)",
          "target-text-offset": 20,
          "color": "data(textColor)",
          "font-family": "Helvetica, Arial, sans-serif",
          "font-size": 11,
          "text-background-color": "white",
          "text-background-opacity": 0.8,
          "text-background-padding": 2
        }, freeStyle)
      },
      { selector: "edge.line", style: { "target-arrow-shape": "none" } },
      { selector: "edge.generalization", style: { "target-arrow-fill": "hollow" } },
      { selector: "edge:loop", style: { "curve-style": "bezier", "control-point-step-size": "data(loopSize)", "loop-direction": "-45deg", "loop-sweep": "-60deg" } }
    ],
    layout: { name: "preset", fit: false }
  });
  const leafNodes = cy.nodes().not(".triple, .attached");
  // Fits the triple boxes around their members, from the innermost to the outermost.
  let fitting = false;
  function fitGroups() {
    fitting = true;
    const boxes = new Map();
    const box = n => boxes.get(n.id()) || Object.assign({ width: n.data("width"), height: n.data("height") }, n.position());
    info.groups.forEach(id => {
      const g = cy.getElementById(id);
      const b = enclose(info.members.get(id).map(m => box(cy.getElementById(m))), paddingOf(byId.get(id)));
      boxes.set(id, b);
      g.data({ width: b.width, height: b.height });
      g.position({ x: b.x, y: b.y });
    });
    placeAttached(info, links, id => box(cy.getElementById(id))).forEach((p, id) => cy.getElementById(id).position(p));
    fitting = false;
  }
  // The force layout does not know the figures, and it would mix their boxes.
  if (!placed && leafNodes.length > 0 && !nodes.some(isFigure)) {
    leafNodes.union(leafNodes.edgesWith(leafNodes)).layout({
        name: "cose",
        animate: false,
        randomize: false,
        fit: true,
        padding: 30,
        nodeDimensionsIncludeLabels: true,
        // The defaults of cose suit small nodes. These keep boxes of text apart.
        idealEdgeLength: () => 2 * options.spacing + 40,
        nodeRepulsion: () => 125 * options.spacing * options.spacing,
        nodeOverlap: options.spacing,
        componentSpacing: 2 * options.spacing
    }).run();
  }
  fitGroups();
  cy.fit(undefined, 30);
  cy.remove("edge.proxy");
  // A connector keeps its Graphviz route while both of its boxes are where Graphviz put them.
  function atHome(node) {
    const home = node.data("home"), p = node.position();
    return home !== null && Math.abs(p.x - home.x) < 1 && Math.abs(p.y - home.y) < 1;
  }
  function restyle(edge) {
    const style = routeStyles.get(edge.id());
    if (!style) { return; }
    if (atHome(edge.source()) && atHome(edge.target())) { edge.style(style); } else { edge.removeStyle(); }
  }
  // A triple box is at home while the boxes inside it are.
  cy.nodes(".triple").forEach(n => n.data("home", placed ? Object.assign({}, n.position()) : null));
  cy.edges().forEach(restyle);
  // Dragging a triple box moves every box inside it.
  let last = null;
  cy.on("grab", "node.triple", event => { last = Object.assign({}, event.target.position()); });
  cy.on("drag", "node.triple", event => {
    if (fitting || !last) { return; }
    const p = event.target.position(), dx = p.x - last.x, dy = p.y - last.y;
    last = Object.assign({}, p);
    info.leaves(event.target.id()).forEach(id => {
      const n = cy.getElementById(id), q = n.position();
      n.position({ x: q.x + dx, y: q.y + dy });
    });
  });
  cy.on("free", "node.triple", () => { last = null; });
  // A box that moves refits the triple boxes around it.
  cy.on("position", "node", event => {
    if (fitting) { return; }
    const n = event.target;
    if (!n.hasClass("triple")) { fitGroups(); }
    const moved = [n.id()].concat(info.containers(n.id()));
    moved.forEach(id => cy.getElementById(id).connectedEdges().forEach(restyle));
  });
  cy.on("dbltap", "node, edge", event => openLink(event.target.data("href")));
})().catch(error => console.error("rudof: could not draw the diagram", error));"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::web::GRAPHVIZ_SCRIPT_URL;
    use crate::backends::web::test_support::{check_page, embedded_options, sample_diagram};
    use crate::config::{EdgeShape, Layout, VizConfig};
    use crate::model::{Direction, LineType};

    fn render_to_string(backend: &CytoscapeBackend, diagram: &Diagram) -> String {
        let mut out = Vec::new();
        backend.render(diagram, &mut out).expect("render should succeed");
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn writes_a_standalone_page_that_loads_the_library() {
        let html = render_to_string(&CytoscapeBackend::default(), &sample_diagram());
        check_page(&html, CYTOSCAPE_SCRIPT_URL);
    }

    #[test]
    fn loads_the_library_from_a_custom_url() {
        let backend = CytoscapeBackend::new("lib/cytoscape.js");
        let html = render_to_string(&backend, &sample_diagram());
        check_page(&html, "lib/cytoscape.js");
    }

    #[test]
    fn embeds_the_whole_diagram() {
        let html = render_to_string(&CytoscapeBackend::default(), &sample_diagram());
        let json = check_page(&html, CYTOSCAPE_SCRIPT_URL);
        assert_eq!(json["nodes"].as_array().unwrap().len(), 4);
        assert_eq!(json["edges"].as_array().unwrap().len(), 3);
        assert_eq!(json["nodes"][3]["label"], "</script><script>alert(1)</script>");
    }

    #[test]
    fn renders_an_empty_diagram() {
        let html = render_to_string(&CytoscapeBackend::default(), &Diagram::new());
        let json = check_page(&html, CYTOSCAPE_SCRIPT_URL);
        assert!(json["nodes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn draws_the_diagram_with_the_library() {
        let html = render_to_string(&CytoscapeBackend::default(), &sample_diagram());
        assert!(html.contains("cytoscape({"));
        assert!(html.contains("grabbable: true"), "missing grabbable: true");
        assert!(html.contains(r#"name: "cose""#));
    }

    #[test]
    fn the_default_page_uses_the_force_layout_and_does_not_load_graphviz() {
        let html = render_to_string(&CytoscapeBackend::default(), &sample_diagram());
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
            let html = render_to_string(&CytoscapeBackend::default().with_config(config), &sample_diagram());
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
        let html = render_to_string(&CytoscapeBackend::default().with_config(config), &diagram);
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
        let html = render_to_string(&CytoscapeBackend::default(), &diagram);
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
        let backend = CytoscapeBackend::default()
            .with_config(config)
            .with_graphviz_url("lib/graphviz.js");
        let html = render_to_string(&backend, &sample_diagram());
        assert_eq!(embedded_options(&html)["graphvizUrl"], "lib/graphviz.js");
    }
}

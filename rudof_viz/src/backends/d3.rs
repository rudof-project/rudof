//! Renders a [`Diagram`] as a standalone HTML page that draws it with [D3](https://d3js.org).
//! The user can drag the boxes, zoom and pan. The page loads D3 from a CDN. With a Graphviz
//! [`Layout`], the page also loads Graphviz, compiled to WebAssembly, to place the boxes and
//! route the connectors.

pub use crate::backends::web::GRAPHVIZ_SCRIPT_URL;
use crate::backends::web::{PageOptions, PageSpec, embeddable_json, write_page};
use crate::config::VizConfig;
use crate::model::Diagram;
use crate::render::{DiagramRenderer, RenderError};
use serde::Serialize;
use std::io::Write;

/// The D3 script that the page loads by default.
pub const D3_SCRIPT_URL: &str = "https://cdn.jsdelivr.net/npm/d3@7.9.0/dist/d3.min.js";

/// Renders a [`Diagram`] as an interactive HTML page that uses D3.
#[derive(Debug, Clone)]
pub struct D3Backend {
    script_url: String,
    graphviz_url: String,
    config: VizConfig,
}

impl D3Backend {
    /// Creates a backend whose pages load D3 from `script_url`, for example a local copy.
    pub fn new(script_url: impl Into<String>) -> Self {
        D3Backend {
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

    /// The URL the pages load D3 from.
    pub fn script_url(&self) -> &str {
        &self.script_url
    }

    /// The URL a page with a Graphviz layout loads Graphviz from.
    pub fn graphviz_url(&self) -> &str {
        &self.graphviz_url
    }

    /// The settings of the pages.
    pub fn config(&self) -> &VizConfig {
        &self.config
    }

    /// The settings of `config` for `diagram`, with every default resolved.
    fn page_options(&self, diagram: &Diagram) -> D3Options<'_> {
        let page = PageOptions::new(&self.config, diagram, &self.graphviz_url);
        let physics = self.config.d3.physics.unwrap_or(page.graphviz_engine.is_none());
        D3Options { page, physics }
    }
}

impl Default for D3Backend {
    fn default() -> Self {
        D3Backend::new(D3_SCRIPT_URL)
    }
}

impl DiagramRenderer for D3Backend {
    fn render<W: Write>(&self, diagram: &Diagram, writer: &mut W) -> Result<(), RenderError> {
        let spec = PageSpec {
            library: "D3",
            script_urls: &[&self.script_url],
            style: STYLE,
            script: SCRIPT,
            options: embeddable_json(&self.page_options(diagram))?,
        };
        write_page(diagram, &spec, writer)
    }
}

/// The options that the page script reads: the shared ones, and those of D3 only.
#[derive(Debug, Serialize)]
struct D3Options<'a> {
    #[serde(flatten)]
    page: PageOptions<'a>,
    physics: bool,
}

const STYLE: &str = r#"svg { display: block; }
svg text { font: 12px Helvetica, Arial, sans-serif; }
.node, .group { cursor: grab; }
.node:active, .group:active { cursor: grabbing; }
.node a text { fill: #0645ad; text-decoration: underline; }
.edge-label, .edge-decoration { font-size: 11px; paint-order: stroke; stroke: white; stroke-width: 3px; stroke-linejoin: round; }"#;

// The page places the boxes with a force layout, or with Graphviz. An edge keeps its Graphviz
// route while both of its boxes stay where Graphviz put them. A node stays where the user drops it.
const SCRIPT: &str = r#"const container = document.getElementById("diagram");
const svg = d3.select(container).append("svg").attr("width", "100%").attr("height", "100%");
const defs = svg.append("defs");
const markers = new Map();
function marker(edge) {
  const key = edge.kind + "-" + edge.color;
  if (!markers.has(key)) {
    const id = "arrow-" + markers.size;
    markers.set(key, id);
    defs.append("marker").attr("id", id).attr("viewBox", "0 -5 10 10").attr("refX", 10).attr("refY", 0)
      .attr("markerWidth", 12).attr("markerHeight", 12).attr("markerUnits", "userSpaceOnUse").attr("orient", "auto")
      .append("path").attr("d", "M0,-5L10,0L0,5Z")
      .attr("fill", edge.kind === "generalization" ? "white" : edge.color).attr("stroke", edge.color);
  }
  return "url(#" + markers.get(key) + ")";
}
const root = svg.append("g");
const zoom = d3.zoom().scaleExtent([0.05, 8]).on("zoom", event => root.attr("transform", event.transform));
svg.call(zoom).on("dblclick.zoom", null);

(async function () {
  const all = diagram.nodes.map(n => Object.assign({}, n, nodeSize(n)));
  const byId = new Map(all.map(n => [n.id, n]));
  const info = groupInfo(all);
  // The simulation moves the boxes. A triple box follows the boxes inside it.
  const nodes = all.filter(isFree);
  const attached = all.filter(n => n.attachedTo);
  const groups = info.groups.map(id => byId.get(id));
  const links = diagram.edges.filter(e => byId.has(e.source) && byId.has(e.target)).map(e => Object.assign({}, e));
  assignBends(links);
  const placed = await placeWithGraphviz(all, links);
  const start = placed ? placed.positions : startLayout(all, info, diagram.edges);
  // From the innermost triple box to the outermost one, so a box fits around the boxes inside it.
  function fitGroups() {
    groups.forEach(g => Object.assign(g, enclose(info.members.get(g.id).map(id => byId.get(id)), paddingOf(g))));
    placeAttached(info, links, id => byId.get(id)).forEach((p, id) => Object.assign(byId.get(id), p));
  }
  nodes.forEach(n => {
    const p = start.get(n.id);
    Object.assign(n, { x: p.x, y: p.y, startX: p.x, startY: p.y, home: placed ? { x: p.x, y: p.y } : null });
  });
  if (placed) { links.forEach(l => { l.route = placed.routes.get(l.id) || null; }); }
  fitGroups();

  // The point where the line from the center of `n` toward (px, py) leaves its box.
  function boundary(n, px, py) {
    const dx = px - n.x, dy = py - n.y;
    if (dx === 0 && dy === 0) { return { x: n.x, y: n.y }; }
    let t;
    if (n.shape === "cloud" || n.shape === "ellipse" || n.shape === "barrel" || (isGroup(n) && n.outline === "cloud")) {
      const a = n.width / 2, b = n.height / 2;
      t = 1 / Math.sqrt((dx * dx) / (a * a) + (dy * dy) / (b * b));
    } else if (n.shape === "hexagon") {
      t = Math.min((n.width / 2) / (Math.abs(dx) + Math.abs(dy) * 2 * sideOf(n.width) / n.height), (n.height / 2) / Math.abs(dy));
    } else {
      t = Math.min((n.width / 2) / Math.abs(dx), (n.height / 2) / Math.abs(dy));
    }
    return { x: n.x + dx * t, y: n.y + dy * t };
  }
  function atHome(n) {
    if (isGroup(n)) { return info.leaves(n.id).every(id => atHome(byId.get(id))); }
    return Boolean(n.home) && Math.abs(n.x - n.home.x) < 1 && Math.abs(n.y - n.home.y) < 1;
  }
  function selfLoop(l, s) {
    const k = 30 + 15 * l.index;
    const a = { x: s.x + s.width / 4, y: s.y - s.height / 2 };
    const b = { x: s.x + s.width / 2, y: s.y - s.height / 4 };
    return {
      path: `M${a.x},${a.y}C${a.x},${a.y - k} ${b.x + k},${b.y} ${b.x},${b.y}`,
      label: { x: b.x + k * 0.6, y: a.y - k * 0.6 },
      decoration: { x: b.x + 14, y: b.y - 8 }
    };
  }
  // Horizontal and vertical segments, with one turn halfway between the boxes.
  function elbow(l, s, t) {
    const gapX = Math.abs(t.x - s.x) - (s.width + t.width) / 2;
    const gapY = Math.abs(t.y - s.y) - (s.height + t.height) / 2;
    const shift = l.bend / 2;
    if (gapY >= gapX) {
      const my = (s.y + t.y) / 2 + shift;
      const a = boundary(s, s.x, my), b = boundary(t, t.x, my);
      return {
        path: `M${a.x},${a.y}V${my}H${b.x}V${b.y}`,
        label: { x: (a.x + b.x) / 2, y: my },
        decoration: { x: b.x + 10, y: b.y + (my < b.y ? -12 : 12) }
      };
    }
    const mx = (s.x + t.x) / 2 + shift;
    const a = boundary(s, mx, s.y), b = boundary(t, mx, t.y);
    return {
      path: `M${a.x},${a.y}H${mx}V${b.y}H${b.x}`,
      label: { x: mx, y: (a.y + b.y) / 2 },
      decoration: { x: b.x + (mx < b.x ? -12 : 12), y: b.y - 10 }
    };
  }
  function geometry(l) {
    const s = byId.get(l.source), t = byId.get(l.target);
    if (l.route && atHome(s) && atHome(t)) { return l.route; }
    if (s === t) { return selfLoop(l, s); }
    if (options.edges === "orthogonal") { return elbow(l, s, t); }
    const dx = t.x - s.x, dy = t.y - s.y, len = Math.hypot(dx, dy) || 1;
    const c = { x: (s.x + t.x) / 2 - dy / len * l.bend, y: (s.y + t.y) / 2 + dx / len * l.bend };
    const a = boundary(s, c.x, c.y), b = boundary(t, c.x, c.y);
    const at = u => ({
      x: (1 - u) * (1 - u) * a.x + 2 * (1 - u) * u * c.x + u * u * b.x,
      y: (1 - u) * (1 - u) * a.y + 2 * (1 - u) * u * c.y + u * u * b.y
    });
    const d = at(0.85);
    return { path: `M${a.x},${a.y}Q${c.x},${c.y} ${b.x},${b.y}`, label: at(0.5), decoration: { x: d.x + 8, y: d.y - 8 } };
  }
  // A point at `fraction` of the length of a drawn path, for routes without a label position.
  function along(path, fraction, offset) {
    const p = path.getPointAtLength(path.getTotalLength() * fraction);
    return { x: p.x + offset, y: p.y - offset };
  }

  const groupLayer = root.append("g").attr("class", "groups");
  // The outermost triple boxes first, so the inner ones are drawn on top of them. The fill is
  // translucent, so two triple boxes that share a box show where they overlap.
  const group = groupLayer.selectAll("g").data(groups.slice().reverse()).join("g").attr("class", "group");
  group.append("title").text(d => d.label);
  group.append("rect").attr("rx", d => d.outline === "cloud" ? 24 : 10)
    .attr("fill", d => d.fill).attr("fill-opacity", 0.6)
    .attr("stroke", d => d.stroke).attr("stroke-width", d => d.strokeWidth)
    .attr("stroke-dasharray", d => dashArray(d.lineStyle));
  const edgeLayer = root.append("g").attr("class", "edges");
  const nodeLayer = root.append("g").attr("class", "nodes");
  const edge = edgeLayer.selectAll("g").data(links).join("g").attr("class", "edge");
  edge.append("path").attr("fill", "none").attr("stroke", d => d.color).attr("stroke-width", d => lineWidth(d.lineStyle))
    .attr("stroke-dasharray", d => dashArray(d.lineStyle)).attr("marker-end", d => d.kind === "line" ? null : marker(d));
  edge.filter(d => d.label).append("text").attr("class", "edge-label").attr("text-anchor", "middle")
    .attr("dominant-baseline", "central").attr("fill", d => d.textColor).text(d => d.label)
    .on("dblclick", (event, d) => openLink(d.href));
  edge.filter(d => d.decoration).append("text").attr("class", "edge-decoration").attr("text-anchor", "middle")
    .attr("dominant-baseline", "central").attr("fill", d => d.textColor).text(d => d.decoration);

  function addText(parent, c) {
    const target = c.href ? parent.append("a").attr("href", c.href).attr("target", "_blank") : parent;
    const text = target.append("text").attr("xml:space", "preserve");
    if (!c.spans) { return text.text(c.text); }
    c.spans.forEach(s => text.append("tspan").text(s.text).attr("fill", s.color));
    return text;
  }
  const node = nodeLayer.selectAll("g").data(nodes.concat(attached)).join("g").attr("class", d => d.attachedTo ? "attached" : "node")
    .on("dblclick", (event, d) => openLink(d.href));
  node.append("title").text(d => d.href || d.label);
  node.each(function (d) {
    const g = d3.select(this);
    if (d.shape === "text") {
      g.append("rect").attr("x", -d.width / 2).attr("y", -d.height / 2).attr("width", d.width).attr("height", d.height)
        .attr("fill", "transparent");
      g.append("text").attr("text-anchor", "middle").attr("dominant-baseline", "central").attr("fill", d.textColor).text(d.label);
      return;
    }
    const shape = d.shape === "hexagon" || d.shape === "barrel"
      ? g.append("path").attr("d", outlinePath(d.shape, d.width, d.height, 0, 0))
      : d.shape === "cloud" || d.shape === "ellipse"
      ? g.append("ellipse").attr("rx", d.width / 2).attr("ry", d.height / 2)
      : g.append("rect").attr("x", -d.width / 2).attr("y", -d.height / 2).attr("width", d.width).attr("height", d.height)
        .attr("rx", isClass(d) ? 0 : d.shape === "rounded" ? 10 : 4);
    shape.attr("fill", d.fill).attr("stroke", d.stroke).attr("stroke-width", d.strokeWidth)
      .attr("stroke-dasharray", dashArray(d.lineStyle));
    if (!isClass(d)) {
      g.append("text").attr("text-anchor", "middle").attr("dominant-baseline", "central").attr("fill", d.textColor).text(d.label);
      return;
    }
    const top = -d.height / 2 + PADDING;
    const title = d.shape === "class";
    const bodyTop = top + (title ? LINE_HEIGHT + PADDING : 0);
    if (title) { g.append("text").attr("text-anchor", "middle").attr("y", top + LINE_HEIGHT / 2)
      .attr("dominant-baseline", "central").attr("font-weight", "bold").text(d.label); }
    function separator(line) {
      g.append("line").attr("x1", -d.width / 2).attr("x2", d.width / 2).attr("y1", line).attr("y2", line)
        .attr("stroke", d.stroke).attr("stroke-width", d.strokeWidth);
    }
    if (title && d.compartments.length > 0) { separator(top + LINE_HEIGHT + PADDING / 2); }
    d.compartments.forEach((c, i) => {
      if (c.separator) { separator(bodyTop + LINE_HEIGHT * i); }
      addText(g, c).attr("x", -d.width / 2 + PADDING)
        .attr("y", bodyTop + LINE_HEIGHT * i + LINE_HEIGHT / 2).attr("dominant-baseline", "central");
    });
  });

  // Keeps the boxes of a figure together, and the figures apart.
  const figures = groups.filter(isFigure);
  function figureForce(alpha) {
    const push = (g, x, y) => info.leaves(g.id).forEach(id => { byId.get(id).vx += x; byId.get(id).vy += y; });
    figures.forEach((g, i) => {
      info.leaves(g.id).forEach(id => {
        const n = byId.get(id);
        n.vx += (g.x - n.x) * 0.15 * alpha;
        n.vy += (g.y - n.y) * 0.15 * alpha;
      });
      figures.slice(i + 1).forEach(h => {
        const dx = h.x - g.x, dy = h.y - g.y;
        const ox = (g.width + h.width) / 2 + options.spacing - Math.abs(dx);
        const oy = (g.height + h.height) / 2 + options.spacing - Math.abs(dy);
        if (ox <= 0 || oy <= 0) { return; }
        const x = ox < oy ? (dx < 0 ? -1 : 1) * ox * 0.25 : 0, y = ox < oy ? 0 : (dy < 0 ? -1 : 1) * oy * 0.25;
        push(h, x, y);
        push(g, -x, -y);
      });
    });
  }
  // Pushes the boxes that are not inside a triple box out of it.
  function groupForce(alpha) {
    fitGroups();
    groups.forEach(g => {
      const inside = new Set(info.leaves(g.id));
      nodes.forEach(n => {
        if (inside.has(n.id)) { return; }
        const dx = n.x - g.x, dy = n.y - g.y;
        const ox = (g.width + n.width) / 2 + options.spacing / 2 - Math.abs(dx);
        const oy = (g.height + n.height) / 2 + options.spacing / 2 - Math.abs(dy);
        if (ox <= 0 || oy <= 0) { return; }
        if (ox < oy) { n.vx += (dx < 0 ? -1 : 1) * ox * alpha; } else { n.vy += (dy < 0 ? -1 : 1) * oy * alpha; }
      });
    });
  }
  const figureOf = id => info.containers(id).find(info.isFigure);
  const crosses = l => figureOf(l.source) !== figureOf(l.target);
  const simulation = d3.forceSimulation(nodes)
    .force("collide", d3.forceCollide().radius(d => Math.hypot(d.width, d.height) / 2 + options.spacing / 4))
    .force("groups", groupForce)
    .force("figures", figureForce);
  if (placed) {
    // Boxes make room for a dragged box, then go back to their Graphviz position.
    simulation.force("x", d3.forceX(d => d.home.x).strength(0.2)).force("y", d3.forceY(d => d.home.y).strength(0.2));
  } else {
    simulation
      .force("link", d3.forceLink(leafEdges(links, info).filter(l => l.source !== l.target)
        .map(l => ({ source: l.source, target: l.target, inner: info.together(l.source, l.target), crosses: crosses(l) })))
        .id(d => d.id)
        // The subject and the object of a triple box stay close. A link that crosses the border of a
        // figure keeps its first length, so it does not pull its box into the figure.
        .distance(l => l.crosses ? Math.hypot(l.source.x - l.target.x, l.source.y - l.target.y) : (Math.hypot(l.source.width, l.source.height) + Math.hypot(l.target.width, l.target.height)) / 2
          + (l.inner ? options.spacing : 2 * options.spacing))
        .strength(l => l.crosses ? 0.2 : l.inner ? 1 : 0.5))
      .force("charge", d3.forceManyBody().strength(-800))
      .force("x", d3.forceX(d => d.startX).strength(0.05))
      .force("y", d3.forceY(d => d.startY).strength(0.05));
  }
  simulation.stop();

  function ticked() {
    fitGroups();
    group.select("rect").attr("x", d => d.x - d.width / 2).attr("y", d => d.y - d.height / 2)
      .attr("width", d => d.width).attr("height", d => d.height);
    node.attr("transform", d => `translate(${d.x},${d.y})`);
    edge.each(function (l) {
      const geo = geometry(l);
      const g = d3.select(this);
      const path = g.select("path").attr("d", geo.path).node();
      const label = geo.label || along(path, 0.5, 0);
      const decoration = geo.decoration || along(path, 0.9, 10);
      g.select(".edge-label").attr("x", label.x).attr("y", label.y);
      g.select(".edge-decoration").attr("x", decoration.x).attr("y", decoration.y);
    });
  }
  function fit() {
    const box = root.node().getBBox();
    if (box.width === 0 || box.height === 0) { return; }
    const width = container.clientWidth, height = container.clientHeight;
    const scale = Math.min(2, 0.9 * Math.min(width / box.width, height / box.height));
    svg.call(zoom.transform, d3.zoomIdentity
      .translate(width / 2 - scale * (box.x + box.width / 2), height / 2 - scale * (box.y + box.height / 2))
      .scale(scale));
  }

  node.filter(isFree).call(d3.drag()
    .on("start", (event, d) => {
      if (options.physics && !event.active) { simulation.alphaTarget(0.3).restart(); }
      d.fx = d.x;
      d.fy = d.y;
    })
    .on("drag", (event, d) => {
      d.fx = event.x;
      d.fy = event.y;
      if (!options.physics) {
        d.x = event.x;
        d.y = event.y;
        ticked();
      }
    })
    .on("end", event => {
      if (options.physics && !event.active) { simulation.alphaTarget(0); }
    }));

  // Dragging a triple box moves every box inside it.
  group.call(d3.drag()
    .on("start", (event, g) => {
      if (options.physics && !event.active) { simulation.alphaTarget(0.3).restart(); }
      info.leaves(g.id).forEach(id => { const n = byId.get(id); n.fx = n.x; n.fy = n.y; });
    })
    .on("drag", (event, g) => {
      info.leaves(g.id).forEach(id => {
        const n = byId.get(id);
        n.fx += event.dx;
        n.fy += event.dy;
        if (!options.physics) {
          n.x = n.fx;
          n.y = n.fy;
        }
      });
      if (!options.physics) { ticked(); }
    })
    .on("end", event => {
      if (options.physics && !event.active) { simulation.alphaTarget(0); }
    }));

  if (!placed) {
    for (let i = 0; i < 300; i++) { simulation.tick(); }
  }
  ticked();
  fit();
  simulation.on("tick", ticked).on("end", () => {
    // Boxes that went back close to their Graphviz position take their Graphviz routes again.
    nodes.forEach(n => {
      if (n.home && n.fx == null && Math.hypot(n.x - n.home.x, n.y - n.home.y) < options.spacing / 4) {
        n.x = n.home.x;
        n.y = n.home.y;
      }
    });
    ticked();
  });
})().catch(error => console.error("rudof: could not draw the diagram", error));"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::web::test_support::{check_page, embedded_options, sample_diagram};
    use crate::config::VizConfig;
    use crate::config::{D3Config, EdgeShape, Layout};
    use crate::model::{Direction, LineType};

    fn render_to_string(backend: &D3Backend, diagram: &Diagram) -> String {
        let mut out = Vec::new();
        backend.render(diagram, &mut out).expect("render should succeed");
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn writes_a_standalone_page_that_loads_the_library() {
        let html = render_to_string(&D3Backend::default(), &sample_diagram());
        check_page(&html, D3_SCRIPT_URL);
    }

    #[test]
    fn loads_the_library_from_a_custom_url() {
        let backend = D3Backend::new("lib/d3.js");
        let html = render_to_string(&backend, &sample_diagram());
        check_page(&html, "lib/d3.js");
    }

    #[test]
    fn embeds_the_whole_diagram() {
        let html = render_to_string(&D3Backend::default(), &sample_diagram());
        let json = check_page(&html, D3_SCRIPT_URL);
        assert_eq!(json["nodes"].as_array().unwrap().len(), 4);
        assert_eq!(json["edges"].as_array().unwrap().len(), 3);
        assert_eq!(json["nodes"][3]["label"], "</script><script>alert(1)</script>");
    }

    #[test]
    fn renders_an_empty_diagram() {
        let html = render_to_string(&D3Backend::default(), &Diagram::new());
        let json = check_page(&html, D3_SCRIPT_URL);
        assert!(json["nodes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn draws_the_diagram_with_the_library() {
        let html = render_to_string(&D3Backend::default(), &sample_diagram());
        assert!(html.contains("d3.forceSimulation"), "missing d3.forceSimulation");
        assert!(html.contains("d3.drag()"), "missing d3.drag()");
        assert!(html.contains("d3.zoom()"), "missing d3.zoom()");
    }

    #[test]
    fn the_default_page_uses_the_force_layout_and_does_not_load_graphviz() {
        let html = render_to_string(&D3Backend::default(), &sample_diagram());
        let options = embedded_options(&html);
        assert_eq!(options["layout"], "force");
        assert!(options["graphvizEngine"].is_null());
        assert_eq!(options["edges"], "straight");
        assert_eq!(options["direction"], "TB");
        assert_eq!(options["spacing"], 40);
        assert_eq!(options["physics"], true);
        assert!(!html.contains(GRAPHVIZ_SCRIPT_URL), "the force layout loads Graphviz");
    }

    #[test]
    fn a_graphviz_layout_loads_graphviz_and_routes_edges_with_it() {
        let config = VizConfig {
            layout: Layout::Layered,
            ..VizConfig::default()
        };
        let html = render_to_string(&D3Backend::default().with_config(config), &sample_diagram());
        let options = embedded_options(&html);
        assert_eq!(options["layout"], "layered");
        assert_eq!(options["graphvizEngine"], "dot");
        assert_eq!(options["graphvizUrl"], GRAPHVIZ_SCRIPT_URL);
        assert_eq!(options["edges"], "spline");
        assert_eq!(options["physics"], false);
        assert!(html.contains("Graphviz.load()"), "the page doesn't run Graphviz");
    }

    #[test]
    fn each_graphviz_layout_selects_its_graphviz_engine() {
        for (layout, engine) in [
            (Layout::Layered, "dot"),
            (Layout::Circular, "circo"),
            (Layout::Radial, "twopi"),
        ] {
            let config = VizConfig {
                layout,
                ..VizConfig::default()
            };
            let html = render_to_string(&D3Backend::default().with_config(config), &sample_diagram());
            assert_eq!(embedded_options(&html)["graphvizEngine"], engine, "{layout:?}");
        }
    }

    #[test]
    fn explicit_settings_win_over_the_defaults_of_the_layout() {
        let config = VizConfig {
            layout: Layout::Layered,
            edges: Some(EdgeShape::Orthogonal),
            direction: Some(Direction::LeftToRight),
            spacing: Some(25),
            d3: D3Config { physics: Some(true) },
        };
        let html = render_to_string(&D3Backend::default().with_config(config), &sample_diagram());
        let options = embedded_options(&html);
        assert_eq!(options["edges"], "orthogonal");
        assert_eq!(options["direction"], "LR");
        assert_eq!(options["spacing"], 25);
        assert_eq!(options["physics"], true);
    }

    #[test]
    fn the_hints_of_the_diagram_apply_when_the_config_does_not_set_them() {
        let diagram = sample_diagram()
            .with_direction(Direction::LeftToRight)
            .with_line_type(LineType::Orthogonal);
        let html = render_to_string(&D3Backend::default(), &diagram);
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
        let backend = D3Backend::default()
            .with_config(config)
            .with_graphviz_url("lib/graphviz.js");
        let html = render_to_string(&backend, &sample_diagram());
        assert_eq!(embedded_options(&html)["graphvizUrl"], "lib/graphviz.js");
    }
}

//! Renders a [`Diagram`] as a standalone HTML page that draws it with [Cytoscape.js](https://js.cytoscape.org).
//! The user can drag the boxes, zoom and pan. The page loads Cytoscape.js from a CDN.

use crate::backends::web::{PageSpec, write_page};
use crate::model::Diagram;
use crate::render::{DiagramRenderer, RenderError};
use std::io::Write;

/// The Cytoscape.js script that the page loads by default.
pub const CYTOSCAPE_SCRIPT_URL: &str = "https://cdn.jsdelivr.net/npm/cytoscape@3.30.2/dist/cytoscape.min.js";

/// Renders a [`Diagram`] as an interactive HTML page that uses Cytoscape.js.
#[derive(Debug, Clone)]
pub struct CytoscapeBackend {
    script_url: String,
}

impl CytoscapeBackend {
    /// Creates a backend whose pages load Cytoscape.js from `script_url`, for example a local copy.
    pub fn new(script_url: impl Into<String>) -> Self {
        CytoscapeBackend {
            script_url: script_url.into(),
        }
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
            options: None,
        };
        write_page(diagram, &spec, writer)
    }
}

// Cytoscape.js draws on a canvas, so a box has one label: the title, then the compartments.
const SCRIPT: &str = r##"function nodeText(n) {
  return [n.label].concat(n.compartments.map(c => c.text)).join("\n");
}
function cytoscapeLineStyle(lineStyle) {
  return lineStyle === "dashed" || lineStyle === "dotted" ? lineStyle : "solid";
}
const nodeIds = new Set(diagram.nodes.map(n => n.id));
const nodesById = new Map(diagram.nodes.map(n => [n.id, n]));
// A loop must reach out of its box, or Cytoscape.js can't draw it.
function loopSize(id) {
  const size = nodeSize(nodesById.get(id));
  return Math.max(size.width, size.height) / 2 + 30;
}
const elements = diagram.nodes.map(n => {
  const size = nodeSize(n);
  return {
    group: "nodes",
    grabbable: true,
    classes: n.shape,
    data: {
      id: n.id, text: nodeText(n), href: n.href, fill: n.fill, stroke: n.stroke, strokeWidth: n.strokeWidth,
      width: size.width, height: size.height
    }
  };
}).concat(diagram.edges.filter(e => nodeIds.has(e.source) && nodeIds.has(e.target)).map(e => ({
  group: "edges",
  classes: e.kind,
  data: {
    id: e.id, source: e.source, target: e.target, label: e.label || "", decoration: e.decoration || "", href: e.href,
    color: e.color, textColor: e.textColor, lineStyle: cytoscapeLineStyle(e.lineStyle), width: lineWidth(e.lineStyle),
    loopSize: loopSize(e.source)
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
        "label": "data(text)",
        "text-wrap": "wrap",
        "text-valign": "center",
        "text-halign": "center",
        "font-family": "Helvetica, Arial, sans-serif",
        "font-size": FONT_SIZE,
        "line-height": LINE_HEIGHT / FONT_SIZE,
        "color": "black"
      }
    },
    { selector: "node.class", style: { "shape": "rectangle", "text-justification": "left" } },
    { selector: "node.cloud", style: { "shape": "ellipse" } },
    { selector: "node:selected", style: { "border-color": "#0645ad", "border-width": 3 } },
    {
      selector: "edge",
      style: {
        "curve-style": "bezier",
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
      }
    },
    { selector: "edge.generalization", style: { "target-arrow-fill": "hollow" } },
    { selector: "edge:loop", style: { "control-point-step-size": "data(loopSize)", "loop-direction": "-45deg", "loop-sweep": "-60deg" } }
  ],
  layout: {
    name: "breadthfirst",
    directed: true,
    padding: 30,
    spacingFactor: 1.2,
    avoidOverlap: true,
    transform: (node, position) => diagram.direction === "LR" ? { x: position.y, y: position.x } : position
  }
});
cy.on("dbltap", "node, edge", event => openLink(event.target.data("href")));"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::web::test_support::{check_page, sample_diagram};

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
        assert!(html.contains(r#"name: "breadthfirst""#));
    }
}

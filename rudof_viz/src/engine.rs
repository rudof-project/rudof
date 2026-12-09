use crate::backends::cytoscape::CytoscapeBackend;
use crate::backends::d3::D3Backend;
use crate::backends::graphviz::GraphVizBackend;
use crate::backends::jointjs::JointJsBackend;
use crate::backends::plantuml::PlantUmlBackend;
use crate::config::VizConfig;
use crate::model::Diagram;
use crate::render::{DiagramRenderer, RenderError};
use std::fmt::{Display, Formatter};
use std::io::Write;
use std::str::FromStr;

/// Selects which `rudof_viz` backend renders a [`Diagram`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VizEngine {
    /// PlantUML, via `java -jar plantuml.jar` (the default, preserving prior behavior).
    #[default]
    PlantUml,
    /// GraphViz, via the `dot` command.
    GraphViz,
    /// An interactive HTML page drawn with [D3](https://d3js.org).
    D3,
    /// An interactive HTML page drawn with [Cytoscape.js](https://js.cytoscape.org).
    Cytoscape,
    /// An interactive HTML page drawn with [JointJS](https://www.jointjs.com).
    JointJs,
}

impl VizEngine {
    /// Whether the engine writes an interactive HTML page instead of an image.
    pub fn is_interactive(&self) -> bool {
        matches!(self, VizEngine::D3 | VizEngine::Cytoscape | VizEngine::JointJs)
    }

    /// The engine for an HTML result when the caller doesn't choose one.
    pub fn default_html() -> VizEngine {
        VizEngine::D3
    }
}

impl Display for VizEngine {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            VizEngine::PlantUml => write!(f, "plantuml"),
            VizEngine::GraphViz => write!(f, "graphviz"),
            VizEngine::D3 => write!(f, "d3"),
            VizEngine::Cytoscape => write!(f, "cytoscape"),
            VizEngine::JointJs => write!(f, "jointjs"),
        }
    }
}

/// Error returned when parsing an unknown [`VizEngine`] name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "Unsupported visualization engine: '{engine}'. Valid engines are: 'plantuml', 'graphviz', 'd3', 'cytoscape', 'jointjs'"
)]
pub struct UnsupportedVizEngine {
    pub engine: String,
}

impl FromStr for VizEngine {
    type Err = UnsupportedVizEngine;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "plantuml" => Ok(VizEngine::PlantUml),
            "graphviz" => Ok(VizEngine::GraphViz),
            "d3" => Ok(VizEngine::D3),
            "cytoscape" => Ok(VizEngine::Cytoscape),
            "jointjs" => Ok(VizEngine::JointJs),
            other => Err(UnsupportedVizEngine {
                engine: other.to_string(),
            }),
        }
    }
}

/// Renders `diagram` to text using `engine`, with the default settings: PlantUML or DOT source,
/// or an HTML page for an interactive engine.
pub fn render_with_engine<W: Write>(diagram: &Diagram, engine: VizEngine, writer: &mut W) -> Result<(), RenderError> {
    render_with_config(diagram, engine, &VizConfig::default(), writer)
}

/// Same as [`render_with_engine`], with the settings of `config`.
pub fn render_with_config<W: Write>(
    diagram: &Diagram,
    engine: VizEngine,
    config: &VizConfig,
    writer: &mut W,
) -> Result<(), RenderError> {
    match engine {
        VizEngine::PlantUml => PlantUmlBackend::default()
            .with_config(config.clone())
            .render(diagram, writer),
        VizEngine::GraphViz => GraphVizBackend::default()
            .with_config(config.clone())
            .render(diagram, writer),
        VizEngine::D3 => D3Backend::default().with_config(config.clone()).render(diagram, writer),
        VizEngine::Cytoscape => CytoscapeBackend::default()
            .with_config(config.clone())
            .render(diagram, writer),
        VizEngine::JointJs => JointJsBackend::default()
            .with_config(config.clone())
            .render(diagram, writer),
    }
}

/// Renders `diagram` as a standalone, interactive HTML page using `engine`, with the default
/// settings. Fails with [`RenderError::NotInteractive`] if `engine` is not interactive (see
/// [`VizEngine::is_interactive`]). Works on `wasm` too, because no external tool runs.
pub fn render_html_with_engine<W: Write>(
    diagram: &Diagram,
    engine: VizEngine,
    writer: &mut W,
) -> Result<(), RenderError> {
    render_html_with_config(diagram, engine, &VizConfig::default(), writer)
}

/// Same as [`render_html_with_engine`], with the settings of `config`.
pub fn render_html_with_config<W: Write>(
    diagram: &Diagram,
    engine: VizEngine,
    config: &VizConfig,
    writer: &mut W,
) -> Result<(), RenderError> {
    if !engine.is_interactive() {
        return Err(RenderError::NotInteractive {
            engine: engine.to_string(),
        });
    }
    render_with_config(diagram, engine, config, writer)
}

/// Renders `diagram` to an image using `engine`, with the default settings. `plantuml_path` is
/// only consulted when `engine` is [`VizEngine::PlantUml`] — GraphViz resolves its `dot`
/// executable via `PATH`. An interactive engine fails with [`RenderError::NoImages`].
pub fn render_image_with_engine<W: Write>(
    diagram: &Diagram,
    format: crate::render::ImageFormat,
    engine: VizEngine,
    plantuml_path: &std::path::Path,
    writer: &mut W,
) -> Result<(), RenderError> {
    render_image_with_config(diagram, format, engine, &VizConfig::default(), plantuml_path, writer)
}

/// Same as [`render_image_with_engine`], with the settings of `config`.
#[cfg(not(target_family = "wasm"))]
pub fn render_image_with_config<W: Write>(
    diagram: &Diagram,
    format: crate::render::ImageFormat,
    engine: VizEngine,
    config: &VizConfig,
    plantuml_path: &std::path::Path,
    writer: &mut W,
) -> Result<(), RenderError> {
    use crate::render::ExternalToolRenderer;

    match engine {
        VizEngine::PlantUml => PlantUmlBackend::new(plantuml_path)
            .with_config(config.clone())
            .render_image(diagram, format, writer),
        VizEngine::GraphViz => GraphVizBackend::default()
            .with_config(config.clone())
            .render_image(diagram, format, writer),
        VizEngine::D3 | VizEngine::Cytoscape | VizEngine::JointJs => Err(RenderError::NoImages {
            engine: engine.to_string(),
        }),
    }
}

/// Rendering images runs an external tool (`dot` or PlantUML), which is not
/// possible on `wasm`: this always fails with
/// [`RenderError::ExternalToolUnavailable`]. [`render_with_config`] still
/// produces the diagram's text, which can be rendered elsewhere.
#[cfg(target_family = "wasm")]
pub fn render_image_with_config<W: Write>(
    _diagram: &Diagram,
    _format: crate::render::ImageFormat,
    engine: VizEngine,
    _config: &VizConfig,
    _plantuml_path: &std::path::Path,
    _writer: &mut W,
) -> Result<(), RenderError> {
    if engine.is_interactive() {
        return Err(RenderError::NoImages {
            engine: engine.to_string(),
        });
    }
    Err(RenderError::ExternalToolUnavailable {
        tool: engine.to_string(),
        error: "external tools can't be run on wasm".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layout;
    use crate::model::{BoxId, DiagramBox, Shape};

    #[test]
    fn default_is_plantuml() {
        assert_eq!(VizEngine::default(), VizEngine::PlantUml);
    }

    #[test]
    fn round_trips_through_display_and_from_str() {
        assert_eq!("plantuml".parse::<VizEngine>().unwrap(), VizEngine::PlantUml);
        assert_eq!("PlantUML".parse::<VizEngine>().unwrap(), VizEngine::PlantUml);
        assert_eq!("graphviz".parse::<VizEngine>().unwrap(), VizEngine::GraphViz);
        assert_eq!(VizEngine::PlantUml.to_string(), "plantuml");
        assert_eq!(VizEngine::GraphViz.to_string(), "graphviz");
    }

    #[test]
    fn parses_the_interactive_engines() {
        assert_eq!("d3".parse::<VizEngine>().unwrap(), VizEngine::D3);
        assert_eq!("Cytoscape".parse::<VizEngine>().unwrap(), VizEngine::Cytoscape);
        assert_eq!("jointjs".parse::<VizEngine>().unwrap(), VizEngine::JointJs);
        assert_eq!(VizEngine::D3.to_string(), "d3");
        assert_eq!(VizEngine::Cytoscape.to_string(), "cytoscape");
        assert_eq!(VizEngine::JointJs.to_string(), "jointjs");
    }

    #[test]
    fn only_the_web_engines_are_interactive() {
        assert!(VizEngine::D3.is_interactive());
        assert!(VizEngine::Cytoscape.is_interactive());
        assert!(VizEngine::JointJs.is_interactive());
        assert!(!VizEngine::PlantUml.is_interactive());
        assert!(!VizEngine::GraphViz.is_interactive());
    }

    #[test]
    fn default_html_engine_is_d3() {
        assert_eq!(VizEngine::default_html(), VizEngine::D3);
    }

    fn one_box_diagram() -> Diagram {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        diagram
    }

    #[test]
    fn renders_html_with_each_interactive_engine() {
        for (engine, library) in [
            (VizEngine::D3, "d3"),
            (VizEngine::Cytoscape, "cytoscape"),
            (VizEngine::JointJs, "joint"),
        ] {
            let mut out = Vec::new();
            render_html_with_engine(&one_box_diagram(), engine, &mut out).unwrap();
            let html = String::from_utf8(out).unwrap();
            assert!(html.starts_with("<!DOCTYPE html>"), "{engine}");
            assert!(html.contains(&format!("/{library}")), "{engine} doesn't load {library}");
        }
    }

    #[test]
    fn render_html_with_config_passes_the_d3_settings_to_the_page() {
        let config = VizConfig {
            layout: Layout::Circular,
            ..VizConfig::default()
        };
        let mut out = Vec::new();
        render_html_with_config(&one_box_diagram(), VizEngine::D3, &config, &mut out).unwrap();
        let html = String::from_utf8(out).unwrap();
        assert!(html.contains("\"graphvizEngine\":\"circo\""), "{html}");
    }

    #[test]
    fn render_with_config_passes_the_settings_to_the_static_engines() {
        let config = VizConfig {
            direction: Some(crate::model::Direction::LeftToRight),
            ..VizConfig::default()
        };
        let mut out = Vec::new();
        render_with_config(&one_box_diagram(), VizEngine::GraphViz, &config, &mut out).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("rankdir=LR;"));
        let mut out = Vec::new();
        render_with_config(&one_box_diagram(), VizEngine::PlantUml, &config, &mut out).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("left to right direction"));
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn render_image_with_config_passes_the_settings_to_dot() {
        if std::process::Command::new("dot").arg("-V").output().is_err() {
            eprintln!("skipping: `dot` is not installed in this environment");
            return;
        }
        let mut diagram = one_box_diagram();
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "B"));
        diagram.add_connector(crate::model::Connector::new(
            BoxId::new(0),
            BoxId::new(1),
            crate::model::ConnectorKind::Association,
        ));
        let svg_of = |config: &VizConfig| {
            let mut out = Vec::new();
            render_image_with_config(
                &diagram,
                crate::render::ImageFormat::Svg,
                VizEngine::GraphViz,
                config,
                std::path::Path::new("plantuml.jar"),
                &mut out,
            )
            .unwrap();
            String::from_utf8(out).unwrap()
        };
        let left_to_right = VizConfig {
            direction: Some(crate::model::Direction::LeftToRight),
            ..VizConfig::default()
        };
        // Two boxes side by side make a picture wider than it is tall.
        let size = |svg: &str| {
            let view_box = svg
                .split("viewBox=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string();
            let numbers: Vec<f64> = view_box.split(' ').map(|n| n.parse().unwrap()).collect();
            (numbers[2], numbers[3])
        };
        let (width, height) = size(&svg_of(&left_to_right));
        assert!(width > height, "{width} x {height}");
        let (width, height) = size(&svg_of(&VizConfig::default()));
        assert!(width < height, "{width} x {height}");
    }

    #[test]
    fn render_html_with_config_passes_the_settings_to_every_interactive_engine() {
        let config = VizConfig {
            layout: Layout::Circular,
            ..VizConfig::default()
        };
        for engine in [VizEngine::D3, VizEngine::Cytoscape, VizEngine::JointJs] {
            let mut out = Vec::new();
            render_html_with_config(&one_box_diagram(), engine, &config, &mut out).unwrap();
            let html = String::from_utf8(out).unwrap();
            assert!(html.contains("\"graphvizEngine\":\"circo\""), "{engine}: {html}");
        }
    }

    #[test]
    fn render_html_with_config_rejects_an_engine_that_is_not_interactive() {
        let mut out = Vec::new();
        let err = render_html_with_config(&one_box_diagram(), VizEngine::GraphViz, &VizConfig::default(), &mut out)
            .unwrap_err();
        assert!(matches!(err, RenderError::NotInteractive { .. }), "{err}");
    }

    #[test]
    fn rejects_html_with_an_engine_that_is_not_interactive() {
        let mut out = Vec::new();
        let err = render_html_with_engine(&one_box_diagram(), VizEngine::PlantUml, &mut out).unwrap_err();
        assert!(
            matches!(err, RenderError::NotInteractive { ref engine } if engine == "plantuml"),
            "{err}"
        );
    }

    #[test]
    fn rejects_images_with_an_interactive_engine() {
        let mut out = Vec::new();
        let err = render_image_with_engine(
            &one_box_diagram(),
            crate::render::ImageFormat::Svg,
            VizEngine::Cytoscape,
            std::path::Path::new("plantuml.jar"),
            &mut out,
        )
        .unwrap_err();
        assert!(
            matches!(err, RenderError::NoImages { ref engine } if engine == "cytoscape"),
            "{err}"
        );
    }

    #[test]
    fn render_with_engine_writes_the_page_of_an_interactive_engine() {
        let mut out = Vec::new();
        render_with_engine(&one_box_diagram(), VizEngine::JointJs, &mut out).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("joint.dia.Paper"));
    }

    #[test]
    fn rejects_unknown_engine() {
        let err = "mermaid".parse::<VizEngine>().unwrap_err();
        assert_eq!(err.engine, "mermaid");
    }
}

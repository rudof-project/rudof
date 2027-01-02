//! Technology-agnostic visualization primitives for rudof.
//!
//! This crate defines a small diagram model (boxes, connectors, styles) and renderer traits
//! that a backend implements for a specific technology. [`backends::plantuml::PlantUmlBackend`]
//! and [`backends::graphviz::GraphVizBackend`] write diagram source and images.
//! [`backends::d3::D3Backend`], [`backends::cytoscape::CytoscapeBackend`] and
//! [`backends::jointjs::JointJsBackend`] write interactive HTML pages. [`VizEngine`] lets a
//! caller pick which one to use at runtime.

pub mod backends;
pub mod config;
mod engine;
pub mod model;
pub mod render;
pub mod style;

pub use backends::{colored, escape_markup, plain_text, read_plantuml, text_with_urls};
pub use config::{D3Config, EdgeShape, Layout, UnknownValue, VizConfig};
pub use engine::{
    UnsupportedVizEngine, VizEngine, render_html_with_config, render_html_with_engine, render_image_with_config,
    render_image_with_engine, render_with_config, render_with_engine,
};
pub use model::{
    BoxId, ClassSkin, Connector, ConnectorKind, Diagram, DiagramBox, DiagramScope, Direction, GroupParts, LineType,
    Nesting, Shape, TripleOutline, TripleParts,
};
#[cfg(not(target_family = "wasm"))]
pub use render::ExternalToolRenderer;
pub use render::{DiagramRenderer, ImageFormat, RenderError};
pub use style::{ArrowStyle, BoxStyle, Color, LineStyle, StyleRule, StyleSheet, UnknownColor};

//! Draws property graphs as diagrams with the backends of [`rudof_viz`].
//!
//! Each node and each edge is a UML-like class box. Its labels are the title, and its record
//! is one compartment with a line per key.

pub mod errors;
mod pg_visualizer_config;
mod visual_pg_graph;

pub use errors::PgVisualizerError;
pub use pg_visualizer_config::PgVisualizationConfig;
pub use rudof_viz::style::BoxStyle as PgBoxStyle;
pub use visual_pg_graph::VisualPGGraph;

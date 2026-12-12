//! Draws SHACL shapes graphs as UML-like class diagrams with the backends of [`rudof_viz`].
//!
//! Each shape is a class box. Its targets and node constraints are the first compartment, and
//! its property shapes are the second, with one line per property shape. A reference to another
//! shape is an arrow, and `sh:or`, `sh:and`, `sh:xone` and `sh:not` are small boxes, as in the
//! UML diagrams of ShEx schemas.

pub mod errors;
mod shacl_visualization_config;
mod visual_shacl_schema;

pub use errors::ShaclVisualizerError;
pub use rudof_viz::style::BoxStyle as ShaclBoxStyle;
pub use shacl_visualization_config::ShaclVisualizationConfig;
pub use visual_shacl_schema::VisualShaclSchema;

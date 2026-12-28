//! Conversions between CoShaMo and UML diagrams

pub mod coshamo2uml;
pub mod shex2uml_config;
pub mod shex2uml_error;
mod text;
pub mod uml2coshamo;

pub use rudof_viz::{Direction, LineType};
pub use shex2uml_config::*;
pub use shex2uml_error::*;
pub(crate) use text::Texts;

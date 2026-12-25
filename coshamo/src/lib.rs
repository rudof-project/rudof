#![doc = include_str!("../README.md")]

mod error;
mod model;
mod options;
mod shacl;
mod shex;
mod yaml;

pub use error::CoShaMoError;
pub use model::{Cardinality, CoShaMo, NodeKind, Property, Shape, ShapeLabel, ValueConstraint};
pub use options::ConversionOptions;
pub use shacl::{Shacl2CoShaMo, coshamo2shacl};
pub use shex::{CoShaMo2ShEx, ShEx2CoShaMo, coshamo2shex};

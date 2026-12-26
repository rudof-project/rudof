#![doc = include_str!("../README.md")]

mod annotations;
mod counting;
mod error;
mod facet;
mod model;
mod options;
mod path;
mod shacl;
mod shex;
mod stem;
mod triple_expr;
mod value;
mod yaml;

pub use annotations::Annotations;
pub use error::{CoShaMoError, ShaclObstacle};
pub use facet::{Bound, Facet, Pattern};
pub use model::{Cardinality, CoShaMo, NodeKind, Property, Shape, ShapeLabel, ValueConstraint};
pub use options::ConversionOptions;
pub use path::Path;
pub use shacl::{Shacl2CoShaMo, coshamo2shacl};
pub use shex::{CoShaMo2ShEx, ShEx2CoShaMo, coshamo2shex};
pub use stem::Stem;
pub use triple_expr::TripleExpr;
pub use value::{Literal, Value};

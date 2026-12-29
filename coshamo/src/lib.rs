#![doc = include_str!("../README.md")]

mod annotations;
mod counting;
#[cfg(feature = "dctap")]
mod dctap;
mod error;
mod facet;
mod model;
mod options;
mod ordered_set;
mod path;
#[cfg(feature = "rdf-config")]
mod rdf_config;
mod reifier;
mod set_constraint;
mod shacl;
mod shacl_triples;
mod shex;
mod stem;
mod triple_expr;
mod value;
mod yaml;

pub use annotations::Annotations;
#[cfg(feature = "dctap")]
pub use dctap::{Dctap2CoShaMo, coshamo2dctap};
pub use error::{CoShaMoError, Obstacle};
pub use facet::{Bound, Facet, Pattern};
pub use model::{Cardinality, CoShaMo, NodeKind, Property, Shape, ShapeLabel, ValueConstraint};
pub use options::ConversionOptions;
pub use ordered_set::OrderedSet;
pub use path::{NonAsserted, Path, PathError};
#[cfg(feature = "rdf-config")]
pub use rdf_config::{RdfConfig2CoShaMo, coshamo2rdf_config};
pub use reifier::{ReifierBlock, TripleTerm};
pub use set_constraint::SetConstraint;
pub use shacl::{Shacl2CoShaMo, coshamo2shacl};
pub use shex::{CoShaMo2ShEx, ShEx2CoShaMo, coshamo2shex};
pub use stem::Stem;
pub use triple_expr::TripleExpr;
pub use value::{Literal, TripleValue, Value};

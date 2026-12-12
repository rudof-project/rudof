//! SHACL 1.2 inference rules.
//!
//! [`infer`] executes the rules of a shapes graph on a data graph, the base graph, and returns the
//! inferred triples: the triples that the rules produce and that are not in the base graph.
//! See <https://www.w3.org/TR/shacl12-inference-rules/>.

mod error;
mod inference_graph;

pub use error::RulesError;
pub use inference_graph::InferenceGraph;

use crate::ir::IRSchema;
use rudof_rdf::rdf_core::NeighsRDF;
use std::fmt::Debug;

/// Executes the default rule set of `schema` on the base graph `data`.
///
/// # Errors
///
/// Returns a [`RulesError`] when the execution of the rule set produces a failure.
pub fn infer<RDF: NeighsRDF + Debug>(_schema: &IRSchema, _data: &RDF) -> Result<InferenceGraph, RulesError> {
    Err(RulesError::NotImplemented)
}

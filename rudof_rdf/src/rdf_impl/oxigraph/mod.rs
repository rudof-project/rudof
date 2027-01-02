//! Oxigraph-based backends for `rudof_rdf`.
//!
//! Bundles the in-memory graph backed by `oxrdf::Graph` and the remote
//! SPARQL endpoint client, both of which rely on the Oxigraph stack.

mod blank_nodes;
mod dataset;
#[cfg(any(all(not(target_family = "wasm"), feature = "sparql"), feature = "jspi"))]
mod endpoint;
#[cfg(any(all(not(target_family = "wasm"), feature = "sparql"), feature = "jspi"))]
mod endpoint_error;
#[cfg(feature = "sparql")]
mod functions;
mod graph_comparison;
mod graph_diff;
#[cfg(any(all(not(target_family = "wasm"), feature = "sparql"), feature = "jspi"))]
pub(crate) mod http;
mod in_memory;
mod in_memory_error;
mod oxrdf_impl;
#[cfg(feature = "sparql")]
mod prebind;
mod turtle_display;

pub use blank_nodes::BlankNodeRenames;
#[cfg(any(all(not(target_family = "wasm"), feature = "sparql"), feature = "jspi"))]
pub use endpoint::{
    DEFAULT_MAX_CONCURRENT_REQUESTS, DEFAULT_MAX_NODES_PER_QUERY, DEFAULT_MIN_REQUEST_INTERVAL_MS, OxigraphEndpoint,
    SparqlVars,
};
#[cfg(any(all(not(target_family = "wasm"), feature = "sparql"), feature = "jspi"))]
pub use endpoint_error::OxigraphEndpointError;
#[cfg(feature = "sparql")]
pub use functions::{QueryFunctions, called_functions};
pub use graph_comparison::{
    GraphRelation, SubgraphMode, compare_graphs, compare_graphs_with, is_isomorphic, is_subgraph, is_subgraph_with,
};
pub use graph_diff::{DEFAULT_EXACT_SEARCH_LIMIT, DiffOptions, GraphDiff, diff_graphs};
pub use in_memory::{OxigraphInMemory, ReaderMode};
pub use in_memory_error::OxigraphInMemoryError;
#[cfg(feature = "sparql")]
pub use prebind::prebind;
pub use turtle_display::{show_term, show_triple, used_prefixes};

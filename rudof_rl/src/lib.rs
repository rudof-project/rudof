//! SPARQL 1.2 RL (the SPARQL Rule Language) for rudof.
//!
//! The crate has the same layers as the ShEx implementation in `shex_ast`:
//!
//! - [`compact`] parses the SPARQL-RL syntax into the [`ast`].
//! - [`ast`] is the abstract syntax of rule sets.
//! - [`ir`] compiles the AST: it checks well-formedness, builds the
//!   dependency graph and stratifies the rules.
//! - [`engine`] evaluates a compiled rule set over a base graph and produces
//!   the inference graph.
//!
//! The inference graph goes to any `rudof_rdf` graph that implements
//! [`BuildRDF`](rudof_rdf::rdf_core::BuildRDF), or to any
//! [`RdfSink`](rudof_rdf_sink::RdfSink).

pub mod ast;
pub mod compact;
pub mod engine;
pub mod ir;
pub mod term;
pub mod vocab;

pub use compact::{ParseError, RuleSetParser};
pub use engine::{EvalError, InferenceGraph, InferenceStrategy};
pub use ir::{CompileError, RuleSetIR};

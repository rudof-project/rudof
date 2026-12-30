//! The custom node expression functions of SHACL 1.2, which a shapes graph declares with
//! `sh:bodyExpression`.
//!
//! Specification: <https://www.w3.org/TR/shacl12-node-expr/#custom-node-expressions>
//!
//! | Module | Content |
//! | --- | --- |
//! | `function` | A declared function, and the arguments of a call |
//! | `parser` | The declarations of the shapes graph, the calls and `shnex:arg` |
//! | `scope` | The variables and the arguments that an expression can read |
//! | `evaluation` | The evaluation of the calls and of `shnex:arg` |
//! | `sparql` | The calls from SPARQL queries |
//! | `writer` | The declarations as RDF |

mod evaluation;
mod function;
mod parser;
mod scope;
#[cfg(feature = "sparql")]
mod sparql;
mod sparql_test;
mod test;
mod writer;

pub use evaluation::{Arg, FunctionCall};
pub use function::{ArgKey, Arguments, FunctionKind, NodeFunction, Parameter};
pub(crate) use parser::{arg, function_call, parse_node_functions};
pub use scope::Scope;
#[cfg(feature = "sparql")]
pub(crate) use sparql::{query_functions, register_query_functions};
pub(crate) use writer::register_function;

//! The SPARQL functions of SHACL 1.2 node expressions, such as `[ sparql:plus ( 38 4 ) ]`.
//!
//! Specification: <https://www.w3.org/TR/shacl12-node-expr/#sparql-functions>
//!
//! | Module | Content |
//! | --- | --- |
//! | `function` | The table of functions: name, SPARQL syntax and number of arguments |
//! | `parser` | From a blank node of the shapes graph to an expression |
//! | `evaluation` | The arguments, their errors, and the functions that accept unbound values |
//! | `native` | The functions about RDF terms, which also work without a SPARQL engine |
//! | `values` | The values of RDF terms that the functions need |
//!
//! The other functions run a SPARQL query. They need the feature `sparql`.

mod evaluation;
mod function;
mod native;
mod parser;
mod test;
mod values;

pub use evaluation::Function;
pub use function::SparqlFunction;
pub(crate) use parser::sparql_function;

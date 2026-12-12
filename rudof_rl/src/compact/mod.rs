//! Parser for the SPARQL-RL syntax.

mod rl_parser;
mod rl_parser_error;

pub use rl_parser::RuleSetParser;
pub use rl_parser_error::ParseError;

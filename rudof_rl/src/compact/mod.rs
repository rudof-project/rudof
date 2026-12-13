//! Parser for the SPARQL-RL syntax.
//!
//! The layout follows the ShEx compact parser of `shex_ast`:
//!
//! - `grammar` has the generic combinators: white space, comments, tokens
//!   and keywords.
//! - `rl_grammar` has the productions of the SPARQL-RL grammar. They produce
//!   the concrete syntax of `grammar_structs`.
//! - `rl_parser` reads the statements one by one, resolves IRIs with the
//!   prefixes and the base declared so far, and expands the shorthands into
//!   the [`ast`](crate::ast).
//!
//! ```
//! use rudof_rl::RuleSetParser;
//!
//! let rule_set = RuleSetParser::parse(
//!     r#"PREFIX : <http://example.org/>
//!        RULE { ?x a :Person } WHERE { ?x :name ?name }"#,
//!     None,
//! )
//! .unwrap();
//! assert_eq!(rule_set.rules.len(), 1);
//! ```

pub(crate) mod grammar;
mod grammar_structs;
mod located_parse_error;
pub(crate) mod rl_grammar;
mod rl_parser;
mod rl_parser_error;

use nom::IResult;
use nom_locate::LocatedSpan;

pub use located_parse_error::LocatedParseError;
pub use rl_parser::RuleSetParser;
pub use rl_parser_error::ParseError;

pub(crate) type IRes<'a, T> = IResult<Span<'a>, T, LocatedParseError>;

/// A [`LocatedSpan`] over the input.
pub(crate) type Span<'a> = LocatedSpan<&'a str>;

//! Abstract syntax of SPARQL-RL rule sets.
//!
//! This follows the abstract syntax of the specification. The parser expands
//! the syntactic shorthands (property and object lists, `[ ]`, `( )`,
//! annotations, reifiers and property paths) into triple patterns, so the
//! AST only has the elements that the specification defines.

mod expression;
mod rule;
mod rule_element;
mod rule_set;
mod triple_pattern;

pub use expression::{BuiltinFunction, Expression, Function};
pub use rule::Rule;
pub use rule_element::{Aggregate, AggregateAssignment, AggregateFunction, RuleElement};
pub use rule_set::{DataBlock, RuleSet};
pub use triple_pattern::{TermPattern, TriplePattern, Var};

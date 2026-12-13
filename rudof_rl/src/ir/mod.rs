//! The internal representation of a rule set after compiling its AST.
//!
//! Compiling a rule set:
//!
//! 1. checks the well-formedness conditions (`well_formed`),
//! 2. compiles each rule (`ast2ir`): variables and the blank nodes of the
//!    body become the slots of a solution, and the blank nodes of the head
//!    become fresh blank node generators,
//! 3. builds the dependency graph and stratifies the rules
//!    (`dependency_graph`).

mod ast2ir;
mod compile_error;
mod dependency_graph;
mod rule_ir;
mod rule_set_ir;
mod well_formed;

pub use compile_error::CompileError;
pub use dependency_graph::{DependencyGraph, DependencyKind};
pub use rule_ir::{
    AggregationIR, ElementIR, PatternTerm, RuleIR, Slot, TemplateTerm, TriplePatternIR, TripleTemplateIR,
};
pub use rule_set_ir::{RuleSetIR, Stratum};

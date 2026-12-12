//! The internal representation of a rule set after compiling its AST.

mod compile_error;
mod rule_set_ir;

pub use compile_error::CompileError;
pub use rule_set_ir::RuleSetIR;

use crate::ast::RuleSet;
use crate::ir::CompileError;

/// A compiled rule set, ready for evaluation.
#[derive(Debug, Clone)]
pub struct RuleSetIR {}

impl RuleSetIR {
    /// Checks the well-formedness conditions of the rule set.
    pub fn check_well_formed(_rule_set: &RuleSet) -> Result<(), CompileError> {
        Err(CompileError::NotImplemented {
            msg: "well-formedness checks are not implemented yet".to_owned(),
        })
    }

    /// Compiles a rule set: checks it, builds the dependency graph and
    /// stratifies the rules.
    pub fn compile(_rule_set: &RuleSet) -> Result<RuleSetIR, CompileError> {
        Err(CompileError::NotImplemented {
            msg: "compiling rule sets is not implemented yet".to_owned(),
        })
    }
}

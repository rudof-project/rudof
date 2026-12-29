use crate::TestSuiteError;
use crate::runner::{TestOutcome, node_expr_outcome};
use std::path::Path;

/// Runs every `sht:EvalNodeExpr` entry of a node expression test manifest
pub fn node_expr_runner(path: String) -> Result<(), TestSuiteError> {
    match node_expr_outcome(Path::new(&path)) {
        TestOutcome::Passed => Ok(()),
        TestOutcome::Failed(message) => {
            println!("❌ {message}");
            Err(TestSuiteError::NotEquals)
        },
    }
}

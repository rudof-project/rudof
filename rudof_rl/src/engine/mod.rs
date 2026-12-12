//! Evaluation of compiled rule sets.

mod context;
mod eval_error;
mod evaluator;
mod expression;
mod graph;
mod inference_graph;

pub use eval_error::EvalError;
pub use inference_graph::InferenceGraph;

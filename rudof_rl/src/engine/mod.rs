//! Evaluation of compiled rule sets.

mod context;
mod eval_error;
mod evaluator;
mod expression;
mod graph;
mod inference_graph;
mod strategy;

pub use eval_error::EvalError;
pub use inference_graph::InferenceGraph;
pub use strategy::InferenceStrategy;

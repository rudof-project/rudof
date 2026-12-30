//! Runner for the W3C SHACL test suites (`sht:Validate`, `sht:EvalNodeExpr`, `sht:EvalOrder`, `sht:Infer`).
//!
//! [`suite::TestSuite`] reads the manifests and runs the tests. [`print_result_mode`] shows the
//! results as text, and [`earl`] writes them as an implementation report for the W3C.

#[cfg(not(target_family = "wasm"))]
pub mod config;
#[cfg(not(target_family = "wasm"))]
pub mod earl;
#[cfg(not(target_family = "wasm"))]
mod error;
#[cfg(not(target_family = "wasm"))]
pub mod ignored;
#[cfg(not(target_family = "wasm"))]
pub mod manifest;
#[cfg(not(target_family = "wasm"))]
pub mod print_result_mode;
#[cfg(not(target_family = "wasm"))]
pub mod run_mode;
#[cfg(not(target_family = "wasm"))]
pub mod run_result;
#[cfg(not(target_family = "wasm"))]
pub mod runner;
#[cfg(not(target_family = "wasm"))]
pub mod suite;

#[cfg(not(target_family = "wasm"))]
pub use error::TestSuiteError;

use crate::TestSuiteError;
use std::marker::PhantomData;
use std::path::Path;

mod criterion;
mod entry;
mod graph;
mod infer;
mod node_expr;
mod order;
mod validate;
mod walker;

pub use criterion::criterion_rank;
pub use entry::ManifestEntry;
pub use graph::ManifestGraph;
pub use infer::{ExpectedInference, InferManifest, InferTest};
pub use node_expr::{NodeExprManifest, NodeExprTest};
pub use order::{OrderManifest, OrderTest, OrderingContext};
pub use validate::{TestInstance, ValidateManifest};
pub use walker::{ManifestTestEntry, ManifestWalker, TestKind};

/// A test manifest of kind `T`
pub struct Manifest<T> {
    graph: ManifestGraph,
    _entry: PhantomData<T>,
}

impl<T: ManifestEntry> Manifest<T> {
    pub fn new(path: &Path) -> Result<Self, TestSuiteError> {
        Ok(Self {
            graph: ManifestGraph::new(path)?,
            _entry: PhantomData,
        })
    }

    pub fn graph(&self) -> &ManifestGraph {
        &self.graph
    }

    /// The test at `index` in the `mf:entries` of the manifest
    pub fn test_at(&mut self, index: usize) -> Result<T, TestSuiteError> {
        let entry = self.graph.entries().get(index).cloned();
        let entry = entry.ok_or_else(|| TestSuiteError::Validation(format!("the manifest has no entry {index}")))?;
        T::parse(&mut self.graph, entry.try_into()?)
    }
}

//! An RDF dataset: a default graph and named graphs.

use super::blank_nodes::{self, BlankNodeRenames};
use oxrdf::{Graph, GraphName, GraphNameRef, NamedOrBlankNode, Quad, QuadRef};
use std::collections::HashMap;
use std::sync::Arc;

/// Each graph is behind an `Arc`, so a copy is cheap until it changes.
#[derive(Clone, Default)]
pub(super) struct Dataset {
    default: Arc<Graph>,
    /// No graph here is empty, because N-Quads and the parsers cannot give empty graphs.
    named: Arc<HashMap<NamedOrBlankNode, Arc<Graph>>>,
}

impl Dataset {
    pub(super) fn default_graph(&self) -> &Graph {
        &self.default
    }

    pub(super) fn default_graph_mut(&mut self) -> &mut Graph {
        Arc::make_mut(&mut self.default)
    }

    /// The graph `name`, to add triples to it.
    pub(super) fn graph_mut(&mut self, name: GraphName) -> &mut Graph {
        let name = match name {
            GraphName::NamedNode(iri) => NamedOrBlankNode::NamedNode(iri),
            GraphName::BlankNode(node) => NamedOrBlankNode::BlankNode(node),
            GraphName::DefaultGraph => return self.default_graph_mut(),
        };
        Arc::make_mut(Arc::make_mut(&mut self.named).entry(name).or_default())
    }

    /// A dataset with the named graph `name` as its default graph.
    pub(super) fn select(&self, name: &NamedOrBlankNode) -> Option<Self> {
        let default = self.named.get(name)?.clone();
        Some(Self {
            default,
            named: Arc::default(),
        })
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &NamedOrBlankNode> {
        self.named.keys()
    }

    pub(super) fn has_named_graphs(&self) -> bool {
        !self.named.is_empty()
    }

    fn is_empty(&self) -> bool {
        self.default.is_empty() && self.named.is_empty()
    }

    fn graphs(&self) -> impl Iterator<Item = (GraphNameRef<'_>, &Graph)> {
        let named = self.named.iter().map(|(name, graph)| (name.as_ref().into(), &**graph));
        std::iter::once((GraphNameRef::DefaultGraph, &*self.default)).chain(named)
    }

    pub(super) fn quads(&self) -> impl Iterator<Item = QuadRef<'_>> {
        self.graphs()
            .flat_map(|(name, graph)| graph.iter().map(move |triple| triple.in_graph(name)))
    }

    pub(super) fn quads_of(&self, name: &NamedOrBlankNode) -> impl Iterator<Item = Quad> {
        let graph = self.named.get(name);
        graph
            .into_iter()
            .flat_map(move |graph| graph.iter().map(move |triple| triple.in_graph(name).into_owned()))
    }

    /// Adds the quads of `document`. The labels of blank nodes that are already in the dataset are other
    /// nodes, so they get a new label. With `known`, the document was read before, and it has the same
    /// nodes again.
    pub(super) fn merge(&mut self, document: Self, known: Option<BlankNodeRenames>) -> BlankNodeRenames {
        if self.is_empty() && known.is_none() {
            *self = document;
            return BlankNodeRenames::new();
        }
        let renames = known.unwrap_or_else(|| document.conflicts(self));
        for (name, graph) in document.graphs().filter(|(_, graph)| !graph.is_empty()) {
            let name = blank_nodes::rename_graph_name(name.into_owned(), &renames);
            blank_nodes::add(self.graph_mut(name), graph, &renames);
        }
        renames
    }

    /// New nodes for the labels of this dataset that `other` also has.
    pub(super) fn conflicts(&self, other: &Self) -> BlankNodeRenames {
        blank_nodes::conflicts(self.quads(), other.quads())
    }

    /// A copy with the new nodes.
    pub(super) fn with_renamed_blank_nodes(&self, renames: &BlankNodeRenames) -> Self {
        let mut renamed = Self::default();
        for (name, graph) in self.graphs() {
            let name = blank_nodes::rename_graph_name(name.into_owned(), renames);
            blank_nodes::add(renamed.graph_mut(name), graph, renames);
        }
        renamed
    }
}

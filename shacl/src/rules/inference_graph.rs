use oxrdf::Graph;

/// The triples inferred by the execution of a rule set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InferenceGraph {
    graph: Graph,
}

impl InferenceGraph {
    pub fn new(graph: Graph) -> Self {
        Self { graph }
    }

    /// The inferred triples.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn into_graph(self) -> Graph {
        self.graph
    }

    /// The number of inferred triples.
    pub fn len(&self) -> usize {
        self.graph.len()
    }

    pub fn is_empty(&self) -> bool {
        self.graph.is_empty()
    }
}

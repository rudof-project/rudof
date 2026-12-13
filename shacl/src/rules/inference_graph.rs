use oxrdf::Graph;
use rudof_rdf_sink::{RdfSink, RdfSinkError};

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

    /// Pushes the inferred triples into `sink`. The caller finishes the sink.
    pub fn write_to(&self, sink: &mut dyn RdfSink) -> Result<(), RdfSinkError> {
        for triple in &self.graph {
            sink.push(triple.into_owned())?;
        }
        Ok(())
    }
}

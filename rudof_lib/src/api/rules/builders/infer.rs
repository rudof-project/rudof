use crate::{
    Result, Rudof,
    api::rules::{InferenceReport, RulesOperations},
    formats::InferenceStrategy,
};
use rudof_rdf_sink::RdfSink;

/// Builder for the `infer` operation.
pub struct InferBuilder<'a> {
    rudof: &'a Rudof,
    sink: &'a mut dyn RdfSink,
    strategy: Option<&'a InferenceStrategy>,
}

impl<'a> InferBuilder<'a> {
    /// Called by `Rudof::infer()`.
    pub(crate) fn new(rudof: &'a Rudof, sink: &'a mut dyn RdfSink) -> Self {
        Self {
            rudof,
            sink,
            strategy: None,
        }
    }

    /// Sets the inference strategy. All strategies give the same triples.
    pub fn with_strategy(mut self, strategy: &'a InferenceStrategy) -> Self {
        self.strategy = Some(strategy);
        self
    }

    /// Infers the triples and pushes them into the sink.
    pub fn execute(self) -> Result<InferenceReport> {
        <Rudof as RulesOperations>::infer(self.rudof, self.strategy, self.sink)
    }
}

use crate::{
    Result, Rudof,
    api::rules::{InferenceReport, RulesOperations},
    formats::{InferenceStrategy, ResultDataFormat},
};
use std::io;

/// Builder for the `serialize_inference` operation.
pub struct SerializeInferenceBuilder<'a, W: io::Write> {
    rudof: &'a Rudof,
    writer: &'a mut W,
    strategy: Option<&'a InferenceStrategy>,
    result_format: Option<&'a ResultDataFormat>,
}

impl<'a, W: io::Write> SerializeInferenceBuilder<'a, W> {
    /// Called by `Rudof::serialize_inference()`.
    pub(crate) fn new(rudof: &'a Rudof, writer: &'a mut W) -> Self {
        Self {
            rudof,
            writer,
            strategy: None,
            result_format: None,
        }
    }

    /// Sets the inference strategy. All strategies give the same triples.
    pub fn with_strategy(mut self, strategy: &'a InferenceStrategy) -> Self {
        self.strategy = Some(strategy);
        self
    }

    /// Sets the RDF format of the inferred triples. Defaults to Turtle.
    pub fn with_result_format(mut self, result_format: &'a ResultDataFormat) -> Self {
        self.result_format = Some(result_format);
        self
    }

    /// Infers the triples and writes them.
    pub fn execute(self) -> Result<InferenceReport> {
        <Rudof as RulesOperations>::serialize_inference(self.rudof, self.strategy, self.result_format, self.writer)
    }
}

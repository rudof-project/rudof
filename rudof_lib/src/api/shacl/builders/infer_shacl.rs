use crate::{
    Result, Rudof,
    api::{rules::InferenceReport, shacl::ShaclOperations},
    formats::ResultDataFormat,
};
use rudof_rdf_sink::RdfSink;
use std::io;

/// Builder for the `infer_shacl` operation.
pub struct InferShaclBuilder<'a> {
    rudof: &'a Rudof,
    sink: &'a mut dyn RdfSink,
    rule_sets: Option<&'a [String]>,
}

impl<'a> InferShaclBuilder<'a> {
    /// Called by `Rudof::infer_shacl()`.
    pub(crate) fn new(rudof: &'a Rudof, sink: &'a mut dyn RdfSink) -> Self {
        Self {
            rudof,
            sink,
            rule_sets: None,
        }
    }

    /// Runs only the rules of these rule sets, and of the rule sets they include, instead of
    /// every rule of the shapes graph. Each one is an IRI or a prefixed name.
    pub fn with_rule_sets(mut self, rule_sets: &'a [String]) -> Self {
        self.rule_sets = Some(rule_sets);
        self
    }

    /// Infers the triples and pushes them into the sink.
    pub fn execute(self) -> Result<InferenceReport> {
        <Rudof as ShaclOperations>::infer_shacl(self.rudof, self.rule_sets, self.sink)
    }
}

/// Builder for the `serialize_shacl_inference` operation.
pub struct SerializeShaclInferenceBuilder<'a, W: io::Write> {
    rudof: &'a Rudof,
    writer: &'a mut W,
    rule_sets: Option<&'a [String]>,
    result_format: Option<&'a ResultDataFormat>,
}

impl<'a, W: io::Write> SerializeShaclInferenceBuilder<'a, W> {
    /// Called by `Rudof::serialize_shacl_inference()`.
    pub(crate) fn new(rudof: &'a Rudof, writer: &'a mut W) -> Self {
        Self {
            rudof,
            writer,
            rule_sets: None,
            result_format: None,
        }
    }

    /// Runs only the rules of these rule sets. See [`InferShaclBuilder::with_rule_sets`].
    pub fn with_rule_sets(mut self, rule_sets: &'a [String]) -> Self {
        self.rule_sets = Some(rule_sets);
        self
    }

    /// Sets the RDF format of the output (Turtle by default).
    pub fn with_result_format(mut self, result_format: &'a ResultDataFormat) -> Self {
        self.result_format = Some(result_format);
        self
    }

    /// Infers the triples and writes them.
    pub fn execute(self) -> Result<InferenceReport> {
        <Rudof as ShaclOperations>::serialize_shacl_inference(
            self.rudof,
            self.rule_sets,
            self.result_format,
            self.writer,
        )
    }
}

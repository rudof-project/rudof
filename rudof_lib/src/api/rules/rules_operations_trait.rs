use crate::{
    Result, Rudof,
    api::rules::implementations::{infer, load_rules, reset_rules, serialize_inference},
    formats::{InferenceStrategy, InputSpec, ResultDataFormat, RulesFormat},
};
use rudof_rdf_sink::RdfSink;
use std::io;

/// What an inference produced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InferenceReport {
    /// The number of inferred triples: the triples that the rules give and that are not in the data.
    pub triples: usize,
}

/// Operations with SPARQL 1.2 RL rule sets: loading them and inferring triples.
pub trait RulesOperations {
    /// Loads a rule set and compiles it. It replaces the rule set loaded before.
    ///
    /// # Arguments
    ///
    /// * `rules` - The rule set: a file, a URL, a string or stdin
    /// * `rules_format` - The format of the rule set (defaults to SPARQL-RL compact syntax)
    /// * `base` - The base IRI for relative IRIs (defaults to the location of the rules)
    ///
    /// # Errors
    ///
    /// Returns an error if the rules cannot be read or parsed, or if they are not well
    /// formed or stratifiable.
    fn load_rules(&mut self, rules: &InputSpec, rules_format: Option<&RulesFormat>, base: Option<&str>) -> Result<()>;

    /// Applies the loaded rule set to the loaded RDF data, and pushes the inferred
    /// triples into `sink`. With no data loaded, the base graph is empty.
    ///
    /// The prefixes of the data and of the rules are declared on the sink first. The
    /// sink is not finished: the caller finishes it.
    ///
    /// # Errors
    ///
    /// Returns an error if no rule set is loaded, if the data cannot be read, or if
    /// the sink rejects a triple.
    fn infer(&self, strategy: Option<&InferenceStrategy>, sink: &mut dyn RdfSink) -> Result<InferenceReport>;

    /// Infers the triples like [`infer`](Self::infer) and writes them to `writer` in
    /// `result_format`, Turtle by default.
    ///
    /// # Errors
    ///
    /// Returns the errors of `infer`, and an error if `result_format` is not an RDF format.
    fn serialize_inference<W: io::Write>(
        &self,
        strategy: Option<&InferenceStrategy>,
        result_format: Option<&ResultDataFormat>,
        writer: &mut W,
    ) -> Result<InferenceReport>;

    /// Forgets the loaded rule set.
    fn reset_rules(&mut self);
}

impl RulesOperations for Rudof {
    fn load_rules(&mut self, rules: &InputSpec, rules_format: Option<&RulesFormat>, base: Option<&str>) -> Result<()> {
        load_rules(self, rules, rules_format, base)
    }

    fn infer(&self, strategy: Option<&InferenceStrategy>, sink: &mut dyn RdfSink) -> Result<InferenceReport> {
        infer(self, strategy, sink)
    }

    fn serialize_inference<W: io::Write>(
        &self,
        strategy: Option<&InferenceStrategy>,
        result_format: Option<&ResultDataFormat>,
        writer: &mut W,
    ) -> Result<InferenceReport> {
        serialize_inference(self, strategy, result_format, writer)
    }

    fn reset_rules(&mut self) {
        reset_rules(self);
    }
}

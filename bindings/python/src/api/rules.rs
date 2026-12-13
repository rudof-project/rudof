use crate::{
    api::PyRudof,
    error::Result,
    formats::{PyInferenceStrategy, PyResultDataFormat, PyRulesFormat},
    guard,
    input::InputArg,
    output,
};
use pyo3::prelude::*;
use rudof_lib::formats::{InferenceStrategy, ResultDataFormat, RulesFormat};

#[cfg_attr(feature = "stub-gen", pyo3_stub_gen_derive::gen_stub_pymethods)]
#[pymethods]
impl PyRudof {
    /// Loads a SPARQL 1.2 RL rule set from a string, file path or URL, and compiles it.
    ///
    /// It replaces the rule set loaded before.
    ///
    /// Args:
    ///     input (str | os.PathLike): Inline rules, file path or URL.
    ///     format (RulesFormat, optional): Rules format. Defaults to ``RulesFormat.Srl``.
    ///     base (str, optional): Base IRI for the relative IRIs of the rules.
    ///
    /// Raises:
    ///     InputError: If the input string, file or URL cannot be resolved.
    ///     RulesError: If the rules cannot be parsed, are not well formed or cannot be stratified.
    #[pyo3(signature = (input, format = None, base = None))]
    fn read_rules(
        &mut self,
        py: Python<'_>,
        input: InputArg,
        format: Option<&PyRulesFormat>,
        base: Option<&str>,
    ) -> Result<()> {
        let InputArg(input) = input;
        let format: Option<RulesFormat> = format.map(Into::into);
        let base = base.map(str::to_owned);
        guard::detached(py, move || {
            let mut b = self.inner.load_rules(&input);
            if let Some(f) = &format {
                b = b.with_rules_format(f);
            }
            if let Some(base) = &base {
                b = b.with_base(base);
            }
            b.execute()
        })?;
        Ok(())
    }

    /// Applies the loaded rules to the loaded RDF data and returns the inferred triples.
    ///
    /// The result has only the triples that are not in the data. With no data loaded,
    /// the rules apply to an empty graph.
    ///
    /// Args:
    ///     format (ResultDataFormat, optional): RDF format of the result. Defaults to
    ///         ``ResultDataFormat.Turtle``.
    ///     strategy (InferenceStrategy, optional): Inference strategy. Defaults to
    ///         ``InferenceStrategy.Naive``.
    ///
    /// Returns:
    ///     str: The inferred triples.
    ///
    /// Raises:
    ///     RulesError: If no rules are loaded, if the format is not an RDF format, or if
    ///         the inference fails.
    #[pyo3(signature = (format = None, strategy = None))]
    fn infer(
        &self,
        py: Python<'_>,
        format: Option<&PyResultDataFormat>,
        strategy: Option<&PyInferenceStrategy>,
    ) -> Result<String> {
        let format: Option<ResultDataFormat> = format.map(Into::into);
        let strategy: Option<InferenceStrategy> = strategy.map(Into::into);
        output::capture_string_detached(py, move |w| {
            let mut b = self.inner.serialize_inference(w);
            if let Some(f) = &format {
                b = b.with_result_format(f);
            }
            if let Some(s) = &strategy {
                b = b.with_strategy(s);
            }
            b.execute().map(|_| ())
        })
    }

    /// Runs the SHACL 1.2 inference rules of the loaded shapes on the loaded RDF data
    /// and returns the inferred triples.
    ///
    /// The result has only the triples that are not in the data. With no data loaded,
    /// the rules apply to an empty graph.
    ///
    /// Args:
    ///     format (ResultDataFormat, optional): RDF format of the result. Defaults to
    ///         ``ResultDataFormat.Turtle``.
    ///     rule_sets (list[str], optional): Run only the rules of these rule sets. A rule
    ///         set is an IRI or a prefixed name of the shapes graph.
    ///
    /// Returns:
    ///     str: The inferred triples.
    ///
    /// Raises:
    ///     ShaclError: If no shapes are loaded, if the format is not an RDF format, or if
    ///         the inference fails.
    #[pyo3(signature = (format = None, rule_sets = None))]
    fn infer_shacl(
        &self,
        py: Python<'_>,
        format: Option<&PyResultDataFormat>,
        rule_sets: Option<Vec<String>>,
    ) -> Result<String> {
        let format: Option<ResultDataFormat> = format.map(Into::into);
        let rule_sets = rule_sets.unwrap_or_default();
        output::capture_string_detached(py, move |w| {
            let mut b = self.inner.serialize_shacl_inference(w).with_rule_sets(&rule_sets);
            if let Some(f) = &format {
                b = b.with_result_format(f);
            }
            b.execute().map(|_| ())
        })
    }

    /// Forgets the loaded rule set.
    fn reset_rules(&mut self) {
        self.inner.reset_rules().execute();
    }
}

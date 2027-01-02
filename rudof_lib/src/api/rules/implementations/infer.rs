use crate::{
    Result, Rudof,
    api::rules::InferenceReport,
    errors::RulesError,
    formats::InferenceStrategy,
    types::Data,
    utils::{resolution_prefixmap, warn_about_named_graphs},
};
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rdf_sink::RdfSink;
use rudof_rl::{InferenceGraph, RuleSetIR};

pub fn infer(rudof: &Rudof, strategy: Option<&InferenceStrategy>, sink: &mut dyn RdfSink) -> Result<InferenceReport> {
    let rules = rudof.rules.as_ref().ok_or(RulesError::NoRulesLoaded)?;
    let strategy = strategy.copied().unwrap_or_default();

    // The data prefixes, with the prefixes of the rules on top: the inferred
    // triples use the vocabulary of the rules.
    let mut prefixmap = match &rudof.data {
        Some(Data::RDFData(rdf)) => resolution_prefixmap(rudof, rdf),
        _ => rudof.prefixes.clone().unwrap_or_default(),
    };
    prefixmap.merge(rules.prefixmap().clone());
    sink.declare_prefixes(prefixmap)
        .map_err(|e| RulesError::FailedWritingTriples { error: e.to_string() })?;

    let inferred = match &rudof.data {
        Some(Data::RDFData(rdf)) => {
            warn_about_named_graphs(rdf, "the inference");
            run(rules, rdf.as_ref(), strategy)?
        },
        _ => run(rules, &OxigraphInMemory::new(), strategy)?,
    };
    inferred
        .write_to(sink)
        .map_err(|e| RulesError::FailedWritingTriples { error: e.to_string() })?;
    Ok(InferenceReport {
        triples: inferred.len(),
    })
}

fn run<R: NeighsRDF>(rules: &RuleSetIR, data: &R, strategy: InferenceStrategy) -> Result<InferenceGraph> {
    Ok(rules.infer_with(data, strategy).map_err(|e| match e {
        rudof_rl::EvalError::BaseGraph { msg } => RulesError::FailedReadingData { error: msg },
        other => RulesError::FailedInference {
            error: other.to_string(),
        },
    })?)
}

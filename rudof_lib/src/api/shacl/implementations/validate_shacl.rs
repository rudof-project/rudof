use crate::{
    Result, Rudof,
    errors::{DataError, ShaclError},
    formats::{ShaclFetchStrategy, ShaclValidationMode},
    types::Data,
    utils::{declare_data_prefixes, warn_about_named_graphs},
};
use rudof_rdf_sink::TriplesSink;
use shacl::ir::IRSchema;
use shacl::validator::processor::{CachedDataValidation, GraphValidation, ShaclProcessor};
use shacl::validator::store::Graph;
use std::borrow::Cow;

pub fn validate_shacl(rudof: &mut Rudof, mode: Option<&ShaclValidationMode>) -> Result<()> {
    validate_shacl_with(rudof, mode, None, ShaclSinks::default())
}

/// The sinks of one SHACL validation, see [`validate_shacl_with`].
#[derive(Debug, Default, Clone)]
pub struct ShaclSinks {
    /// Receives every triple the validation reads.
    pub read: Option<TriplesSink>,
    /// Receives the valid subgraph: the triples read while validating the
    /// conformant `(focus node, shape)` pairs, following the conformant pairs
    /// they rely on.
    pub valid: Option<TriplesSink>,
    /// Receives the invalid subgraph: the triples read that are not valid.
    pub invalid: Option<TriplesSink>,
}

/// Like [`validate_shacl`], with `fetch_strategy`, if given, overriding the
/// configured `[shacl] fetch_strategy` for this call, and the `sinks` given
/// receiving the triples this validation reads, the valid subgraph and the
/// invalid subgraph. The sinks need the native validation mode.
pub fn validate_shacl_with(
    rudof: &mut Rudof,
    mode: Option<&ShaclValidationMode>,
    fetch_strategy: Option<ShaclFetchStrategy>,
    sinks: ShaclSinks,
) -> Result<()> {
    let mut shacl_config = rudof.config().execute().shacl().clone();
    if let Some(strategy) = fetch_strategy {
        shacl_config = shacl_config.with_fetch_strategy(strategy);
    }
    declare_data_prefixes(
        rudof,
        sinks.read.iter().chain(sinks.valid.iter()).chain(sinks.invalid.iter()),
    )?;
    if let Some(sink) = sinks.read {
        shacl_config = shacl_config.with_read_sink(sink);
    }
    if let Some(sink) = sinks.valid {
        shacl_config = shacl_config.with_valid_sink(sink);
    }
    if let Some(sink) = sinks.invalid {
        shacl_config = shacl_config.with_invalid_sink(sink);
    }

    let (data, shacl_schema_ir) = validate_loaded_data_schema_and_shapes(rudof)?;
    let shacl_schema_ir = shacl_schema_ir.as_ref();

    let mode = mode.copied().unwrap_or_default();

    let mut rdf_data = data.unwrap_rdf_mut().clone();
    warn_about_named_graphs(&rdf_data, "the SHACL validation");

    // Data from SPARQL endpoints is read through a cache and never scanned as
    // a whole (see `CachedDataValidation`); data in memory is validated as is.
    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    let from_endpoints = !rdf_data.use_endpoints().is_empty();
    #[cfg(all(target_family = "wasm", not(feature = "jspi")))]
    let from_endpoints = false;

    // The rules that `sh:entailment` selects run first, and their inferences are validated too
    if !shacl_schema_ir.rules().entailments.is_empty() {
        if from_endpoints {
            return Err(ShaclError::FailedShaclInference {
                error: "sh:entailment needs the data in memory, not in a SPARQL endpoint".to_owned(),
            }
            .into());
        }
        shacl_schema_ir
            .check_service(shacl_config.allow_service())
            .map_err(|e| ShaclError::FailedShaclInference { error: e.to_string() })?;
        shacl::rules::entail(shacl_schema_ir, &mut rdf_data)
            .map_err(|e| ShaclError::FailedShaclInference { error: e.to_string() })?;
    }

    let result = if from_endpoints {
        let mut validator = CachedDataValidation::new(rdf_data);
        ShaclProcessor::validate(&mut validator, shacl_schema_ir, &mode.into(), &shacl_config)
    } else {
        let graph: Graph = rdf_data.into();
        let mut validator: GraphValidation = graph.into();
        ShaclProcessor::validate(&mut validator, shacl_schema_ir, &mode.into(), &shacl_config)
    }
    .map_err(|e| ShaclError::FailedShaclValidation { error: e.to_string() })?;

    rudof.shacl_validation_results = Some(result);

    Ok(())
}

fn validate_loaded_data_schema_and_shapes(rudof: &mut Rudof) -> Result<(&mut Data, Cow<'_, IRSchema>)> {
    let data = rudof.data.as_mut().ok_or(Box::new(DataError::NoDataLoaded))?;

    if !data.is_rdf() {
        Err(Box::new(DataError::NoRdfDataLoaded))?
    }

    let shapes = rudof.shacl_shapes.as_ref().ok_or(ShaclError::NoShaclShapesLoaded)?;
    let shacl_schema_ir = shapes.for_data(data.unwrap_rdf_mut())?;

    Ok((data, shacl_schema_ir))
}

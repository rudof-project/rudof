use crate::{
    Result, Rudof,
    api::rules::InferenceReport,
    errors::ShaclError,
    formats::ResultDataFormat,
    types::Data,
    utils::{resolution_prefixmap, warn_about_named_graphs},
};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rdf_sink::{GraphSink, RdfSink, RdfSinkError, WriterSink};
use shacl::ir::IRSchema;
use shacl::rules::{RuleSelection, infer_with};
use std::borrow::Cow;
use std::io;

/// Executes the SHACL rules of the loaded shapes on the loaded data, and pushes the inferred
/// triples into `sink`. With `rule_sets`, only the rules of those rule sets run.
pub fn infer_shacl(rudof: &Rudof, rule_sets: Option<&[String]>, sink: &mut dyn RdfSink) -> Result<InferenceReport> {
    let shapes = rudof.shacl_shapes.as_ref().ok_or(ShaclError::NoShaclShapesLoaded)?;
    let schema = match &rudof.data {
        Some(Data::RDFData(rdf)) => shapes.for_data(rdf)?,
        _ => Cow::Borrowed(&**shapes),
    };
    let schema = schema.as_ref();
    schema
        .check_service(rudof.config().execute().shacl().allow_service())
        .map_err(|e| ShaclError::FailedShaclInference { error: e.to_string() })?;
    let selection = match rule_sets {
        None | Some([]) => RuleSelection::All,
        Some(names) => RuleSelection::RuleSets(names.iter().map(|n| rule_set(schema, n)).collect()),
    };

    // The data prefixes, with the prefixes of the shapes on top: the inferred triples use the
    // vocabulary of the rules
    let mut prefixmap = match &rudof.data {
        Some(Data::RDFData(rdf)) => resolution_prefixmap(rudof, rdf),
        _ => rudof.prefixes.clone().unwrap_or_default(),
    };
    prefixmap.merge(schema.prefix_map().clone());
    let write_error = |e: RdfSinkError| ShaclError::FailedWritingInferredTriples { error: e.to_string() };
    sink.declare_prefixes(prefixmap).map_err(write_error)?;

    let inferred = match &rudof.data {
        Some(Data::RDFData(rdf)) => {
            warn_about_named_graphs(rdf, "the SHACL inference");
            infer_with(schema, rdf.as_ref(), &selection)
        },
        _ => infer_with(schema, &OxigraphInMemory::new(), &selection),
    }
    .map_err(|e| ShaclError::FailedShaclInference { error: e.to_string() })?;
    inferred.write_to(sink).map_err(write_error)?;
    Ok(InferenceReport {
        triples: inferred.len(),
    })
}

/// Infers the triples like [`infer_shacl`] and writes them to `writer` in `result_format`,
/// Turtle by default.
pub fn serialize_shacl_inference<W: io::Write>(
    rudof: &Rudof,
    rule_sets: Option<&[String]>,
    result_format: Option<&ResultDataFormat>,
    writer: &mut W,
) -> Result<InferenceReport> {
    let result_format = result_format.copied().unwrap_or(ResultDataFormat::Turtle);
    let rdf_format: RDFFormat = result_format
        .try_into()
        .map_err(|_| ShaclError::UnsupportedInferenceResultFormat {
            format: result_format.to_string(),
        })?;
    let write_error = |error: String| ShaclError::FailedWritingInferredTriples { error };
    match WriterSink::new(&mut *writer).with_format(&rdf_format) {
        Ok(mut sink) => {
            let report = infer_shacl(rudof, rule_sets, &mut sink)?;
            sink.finish().map_err(|e| write_error(e.to_string()))?;
            Ok(report)
        },
        // RDF/XML, JSON-LD and N3 do not stream: the triples go to a graph first
        Err(RdfSinkError::NotStreamable { .. }) => {
            let mut sink = GraphSink::new(OxigraphInMemory::new());
            let report = infer_shacl(rudof, rule_sets, &mut sink)?;
            sink.finish().map_err(|e| write_error(e.to_string()))?;
            sink.graph()
                .serialize(&rdf_format, writer)
                .map_err(|e| write_error(e.to_string()))?;
            Ok(report)
        },
        Err(e) => Err(write_error(e.to_string()).into()),
    }
}

/// The rule set `name`: an IRI, or a prefixed name with a prefix of the shapes graph.
fn rule_set(schema: &IRSchema, name: &str) -> Object {
    let expanded = name
        .split_once(':')
        .and_then(|(prefix, local)| schema.prefix_map().resolve_prefix_local(prefix, local).ok());
    Object::iri(expanded.unwrap_or_else(|| IriS::new_unchecked(name)))
}

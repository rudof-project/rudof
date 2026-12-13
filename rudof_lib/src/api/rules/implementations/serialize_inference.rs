use crate::{
    Result, Rudof,
    api::rules::{InferenceReport, implementations::infer},
    errors::RulesError,
    formats::{InferenceStrategy, ResultDataFormat},
};
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rdf_sink::{GraphSink, RdfSink, RdfSinkError, WriterSink};
use std::io;

pub fn serialize_inference<W: io::Write>(
    rudof: &Rudof,
    strategy: Option<&InferenceStrategy>,
    result_format: Option<&ResultDataFormat>,
    writer: &mut W,
) -> Result<InferenceReport> {
    let result_format = result_format.copied().unwrap_or(ResultDataFormat::Turtle);
    let rdf_format: RDFFormat = result_format
        .try_into()
        .map_err(|_| RulesError::UnsupportedResultFormat {
            format: result_format.to_string(),
        })?;
    let write_error = |error: String| RulesError::FailedWritingTriples { error };
    match WriterSink::new(&mut *writer).with_format(&rdf_format) {
        Ok(mut sink) => {
            let report = infer(rudof, strategy, &mut sink)?;
            sink.finish().map_err(|e| write_error(e.to_string()))?;
            Ok(report)
        },
        // RDF/XML, JSON-LD and N3 do not stream: the triples go to a graph first.
        Err(RdfSinkError::NotStreamable { .. }) => {
            let mut sink = GraphSink::new(OxigraphInMemory::new());
            let report = infer(rudof, strategy, &mut sink)?;
            sink.finish().map_err(|e| write_error(e.to_string()))?;
            sink.graph()
                .serialize(&rdf_format, writer)
                .map_err(|e| write_error(e.to_string()))?;
            Ok(report)
        },
        Err(e) => Err(write_error(e.to_string()).into()),
    }
}

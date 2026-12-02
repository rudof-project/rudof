//! HTML data: rudof reads the RDF of the microdata and the RDFa in the document.

use crate::{Result, errors::DataError, formats::HtmlExtraction};
use rudof_iri::IriS;
use rudof_microdata::MicrodataParser;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdfa::RdfaParser;
use std::io::Read;

/// Adds the RDF of the HTML of `reader` to `rdf`.
///
/// `extraction` selects microdata, RDFa or both. With both, the two parsers write into
/// the same graph, so the result is the merge of the two. Relative URLs in the document
/// resolve against `base`.
pub(crate) fn merge_html<R: BuildRDF, I: Read>(
    rdf: &mut R,
    reader: &mut I,
    source_name: &str,
    base: &IriS,
    extraction: HtmlExtraction,
) -> Result<()> {
    let error = |error: String| {
        Box::new(DataError::FailedParsingHtmlData {
            source_name: source_name.to_string(),
            base: base.to_string(),
            error,
        })
    };
    let mut html = String::new();
    reader.read_to_string(&mut html).map_err(|e| error(e.to_string()))?;
    if extraction.microdata() {
        MicrodataParser::with_base(base.clone())
            .parse_into(&html, rdf)
            .map_err(|e| error(e.to_string()))?;
    }
    if extraction.rdfa() {
        RdfaParser::with_base(base.clone())
            .parse_into(&html, rdf)
            .map_err(|e| error(e.to_string()))?;
    }
    Ok(())
}

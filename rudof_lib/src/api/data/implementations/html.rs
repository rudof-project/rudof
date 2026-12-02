//! HTML data: rudof reads the RDF of the microdata, the RDFa and the JSON-LD in the document.

use crate::{Result, errors::DataError, formats::HtmlExtraction};
use rudof_iri::IriS;
use rudof_jsonld::JsonLdHtmlParser;
use rudof_microdata::MicrodataParser;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdfa::RdfaParser;
use std::io::Read;

/// Adds the RDF of the HTML of `reader` to `rdf`.
///
/// `extraction` selects microdata, RDFa, JSON-LD, or any of them. With any, the three
/// parsers write into the same graph, so the result is their merge. Relative URLs in the
/// document resolve against `base`.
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
    if extraction.json_ld() {
        // All the JSON-LD script elements, as the toRdf algorithm of JSON-LD 1.1 reads them.
        JsonLdHtmlParser::with_base(base.clone())
            .parse_into(&html, rdf)
            .map_err(|e| error(e.to_string()))?;
    }
    Ok(())
}

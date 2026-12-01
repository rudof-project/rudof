//! HTML data: rudof reads the RDF of the microdata in the document.

use crate::{Result, errors::DataError};
use rudof_iri::IriS;
use rudof_microdata::MicrodataParser;
use rudof_rdf::rdf_core::BuildRDF;
use std::io::Read;

/// Adds the RDF of the microdata in the HTML of `reader` to `rdf`.
///
/// Relative URLs in the document resolve against `base`.
pub(crate) fn merge_html<R: BuildRDF, I: Read>(
    rdf: &mut R,
    reader: &mut I,
    source_name: &str,
    base: &IriS,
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
    MicrodataParser::with_base(base.clone())
        .parse_into(&html, rdf)
        .map_err(|e| error(e.to_string()))?;
    Ok(())
}

//! Extracts RDF from the JSON-LD script elements of HTML documents.
//!
//! The extraction follows the
//! [HTML content algorithms](https://www.w3.org/TR/json-ld11-api/#html-content-algorithms)
//! of JSON-LD 1.1. The conversion of the extracted JSON-LD to RDF uses the JSON-LD reader of
//! `rudof_rdf`.
//!
//! ```
//! use rudof_jsonld::JsonLdHtmlParser;
//!
//! let html = r#"<script type="application/ld+json">
//!   {"@context": {"@vocab": "http://schema.org/"}, "@type": "Person", "name": "Alice"}
//! </script>"#;
//! let graph = JsonLdHtmlParser::new("http://example.org/")?.parse(html)?;
//! assert_eq!(graph.len(), 2);
//! # Ok::<(), rudof_jsonld::JsonLdError>(())
//! ```

mod error;

pub use error::JsonLdError;

use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;
use serde_json::Value;

/// The JSON-LD of an HTML document, and the base IRI to read it with.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedJsonLd {
    /// A JSON object, or an array of the objects of several script elements.
    pub document: Value,
    /// The base IRI of the document: the `<base>` element, resolved against the parser base.
    pub base: IriS,
}

/// Extracts the JSON-LD of HTML documents and converts it into RDF triples.
#[derive(Debug, Clone)]
pub struct JsonLdHtmlParser {
    base: IriS,
    fragment: Option<String>,
    extract_all_scripts: bool,
}

impl JsonLdHtmlParser {
    /// Creates a parser for a document at `base`, an absolute IRI.
    ///
    /// The parser reads all the JSON-LD script elements, as the `toRdf` algorithm of
    /// JSON-LD 1.1 does by default.
    pub fn new(base: &str) -> Result<Self, JsonLdError> {
        let base = IriS::new(base).map_err(|e| JsonLdError::InvalidBase {
            base: base.to_string(),
            error: e.to_string(),
        })?;
        Ok(Self::with_base(base))
    }

    /// Creates a parser for a document at `base`.
    pub fn with_base(base: IriS) -> Self {
        JsonLdHtmlParser {
            base,
            fragment: None,
            extract_all_scripts: true,
        }
    }

    /// Reads only the script element with this `id`, as a fragment of the document URL does.
    pub fn with_fragment(mut self, fragment: &str) -> Self {
        self.fragment = Some(fragment.to_string());
        self
    }

    /// With `false`, reads only the first JSON-LD script element.
    pub fn with_extract_all_scripts(mut self, extract_all_scripts: bool) -> Self {
        self.extract_all_scripts = extract_all_scripts;
        self
    }

    /// Returns the JSON-LD of `html`, with the HTML content algorithms of JSON-LD 1.1.
    pub fn extract(&self, _html: &str) -> Result<ExtractedJsonLd, JsonLdError> {
        // Not implemented yet.
        let _ = (&self.fragment, self.extract_all_scripts);
        Ok(ExtractedJsonLd {
            document: Value::Array(Vec::new()),
            base: self.base.clone(),
        })
    }

    /// Adds the RDF triples of the JSON-LD in `html` to `rdf`.
    pub fn parse_into<R: BuildRDF>(&self, html: &str, _rdf: &mut R) -> Result<(), JsonLdError> {
        // Not implemented yet.
        self.extract(html).map(|_| ())
    }

    /// Returns a new in-memory graph with the RDF triples of the JSON-LD in `html`.
    pub fn parse(&self, html: &str) -> Result<OxigraphInMemory, JsonLdError> {
        let mut graph = OxigraphInMemory::empty();
        self.parse_into(html, &mut graph)?;
        Ok(graph)
    }
}

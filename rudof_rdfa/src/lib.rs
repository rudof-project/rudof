//! Extracts RDF from RDFa in HTML documents.
//!
//! The conversion follows [RDFa Core 1.1](https://www.w3.org/TR/rdfa-core/) with the
//! rules of [HTML+RDFa 1.1](https://www.w3.org/TR/rdfa-in-html/).
//!
//! The parser writes into any [`BuildRDF`] graph with [`RdfaParser::parse_into`].
//! [`RdfaParser::parse`] returns a new in-memory graph.
//!
//! ```
//! use rudof_rdfa::RdfaParser;
//!
//! let html = r#"<div vocab="http://schema.org/" typeof="Person">
//!   <span property="name">Alice</span>
//! </div>"#;
//! let graph = RdfaParser::new("http://example.org/")?.parse(html)?;
//! assert_eq!(graph.len(), 3);
//! # Ok::<(), rudof_rdfa::RdfaError>(())
//! ```

mod error;
mod initial_context;
mod processor;

pub use error::RdfaError;

use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;

/// Converts HTML documents with RDFa into RDF triples.
#[derive(Debug, Clone)]
pub struct RdfaParser {
    base: IriS,
}

impl RdfaParser {
    /// Creates a parser that resolves relative IRIs against `base`.
    ///
    /// `base` must be an absolute IRI. A `<base>` element in the document replaces it.
    pub fn new(base: &str) -> Result<Self, RdfaError> {
        let base = IriS::new(base).map_err(|e| RdfaError::InvalidBase {
            base: base.to_string(),
            error: e.to_string(),
        })?;
        Ok(Self::with_base(base))
    }

    /// Creates a parser that resolves relative IRIs against `base`.
    pub fn with_base(base: IriS) -> Self {
        RdfaParser { base }
    }

    /// Adds the RDF triples of the RDFa in `html` to `rdf`.
    pub fn parse_into<R: BuildRDF>(&self, html: &str, rdf: &mut R) -> Result<(), RdfaError> {
        let document = scraper::Html::parse_document(html);
        processor::Processor::new(rdf).process(&document, &self.base)
    }

    /// Returns a new in-memory graph with the RDF triples of the RDFa in `html`.
    pub fn parse(&self, html: &str) -> Result<OxigraphInMemory, RdfaError> {
        let mut graph = OxigraphInMemory::empty();
        self.parse_into(html, &mut graph)?;
        Ok(graph)
    }
}

// Compiles and runs the Rust examples of the README with `cargo test`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

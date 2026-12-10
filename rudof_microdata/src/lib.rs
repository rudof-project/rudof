//! Extracts RDF from HTML microdata.
//!
//! The conversion follows the W3C [Microdata to RDF](https://w3c.github.io/microdata-rdf/)
//! specification, including vocabulary expansion and the experimental `itemprop-reverse`
//! attribute.
//!
//! The parser writes into any [`BuildRDF`] graph with [`MicrodataParser::parse_into`].
//! [`MicrodataParser::parse`] returns a new in-memory graph.
//!
//! ```
//! use rudof_microdata::MicrodataParser;
//!
//! let html = r#"<div itemscope itemtype="http://schema.org/Person">
//!   <span itemprop="name">Alice</span>
//! </div>"#;
//! let graph = MicrodataParser::new("http://example.org/")?.parse(html)?;
//! assert_eq!(graph.len(), 2);
//! # Ok::<(), rudof_microdata::MicrodataError>(())
//! ```

mod error;
mod extractor;
mod registry;

pub use error::MicrodataError;
pub use registry::Registry;

use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;

/// Converts HTML documents with microdata into RDF triples.
#[derive(Debug, Clone)]
pub struct MicrodataParser {
    base: IriS,
    registry: Registry,
}

impl MicrodataParser {
    /// Creates a parser that resolves relative URLs against `base` and uses the default registry.
    ///
    /// `base` must be an absolute IRI.
    pub fn new(base: &str) -> Result<Self, MicrodataError> {
        let base = IriS::new(base).map_err(|e| MicrodataError::InvalidBase {
            base: base.to_owned(),
            error: e.to_string(),
        })?;
        Ok(Self::with_base(base))
    }

    /// Creates a parser that resolves relative URLs against `base` and uses the default registry.
    pub fn with_base(base: IriS) -> Self {
        MicrodataParser {
            base,
            registry: Registry::default(),
        }
    }

    /// Replaces the vocabulary registry.
    #[must_use]
    pub fn with_registry(mut self, registry: Registry) -> Self {
        self.registry = registry;
        self
    }

    /// Adds the RDF triples of the microdata items in `html` to `rdf`.
    ///
    /// The blank nodes of the items come from [`BuildRDF::add_bnode`].
    pub fn parse_into<R: BuildRDF>(&self, html: &str, rdf: &mut R) -> Result<(), MicrodataError> {
        let document = scraper::Html::parse_document(html);
        extractor::Extractor::new(&document, &self.base, &self.registry, rdf).extract()
    }

    /// Returns a new in-memory graph with the RDF triples of the microdata items in `html`.
    pub fn parse(&self, html: &str) -> Result<OxigraphInMemory, MicrodataError> {
        let mut graph = OxigraphInMemory::empty();
        self.parse_into(html, &mut graph)?;
        Ok(graph)
    }
}

// Compiles and runs the Rust examples of the README with `cargo test`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

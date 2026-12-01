//! Extracts RDF from HTML microdata.
//!
//! The conversion follows the W3C [Microdata to RDF](https://w3c.github.io/microdata-rdf/)
//! specification, including vocabulary expansion and the experimental `itemprop-reverse`
//! attribute.
//!
//! ```
//! use rudof_microdata::{MicrodataParser, Registry};
//!
//! let html = r#"<div itemscope itemtype="http://schema.org/Person">
//!   <span itemprop="name">Alice</span>
//! </div>"#;
//! let triples = MicrodataParser::new("http://example.org/")?.parse(html)?;
//! assert_eq!(triples.len(), 2);
//! # Ok::<(), rudof_microdata::MicrodataError>(())
//! ```

mod error;
mod extractor;
mod registry;

pub use error::MicrodataError;
pub use registry::Registry;

use oxiri::Iri;
use oxrdf::Triple;

/// Converts HTML documents with microdata into RDF triples.
#[derive(Debug, Clone)]
pub struct MicrodataParser {
    base: Iri<String>,
    registry: Registry,
}

impl MicrodataParser {
    /// Creates a parser that resolves relative URLs against `base` and uses the default registry.
    pub fn new(base: &str) -> Result<Self, MicrodataError> {
        let base = Iri::parse(base.to_string()).map_err(|e| MicrodataError::InvalidBase {
            base: base.to_string(),
            error: e.to_string(),
        })?;
        Ok(MicrodataParser {
            base,
            registry: Registry::default(),
        })
    }

    /// Replaces the vocabulary registry.
    pub fn with_registry(mut self, registry: Registry) -> Self {
        self.registry = registry;
        self
    }

    /// Extracts the RDF triples of the microdata items in `html`.
    pub fn parse(&self, html: &str) -> Result<Vec<Triple>, MicrodataError> {
        let document = scraper::Html::parse_document(html);
        extractor::Extractor::new(&document, &self.base, &self.registry).extract()
    }
}

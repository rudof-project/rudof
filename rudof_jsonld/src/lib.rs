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
mod html;

pub use error::JsonLdError;

use std::collections::HashMap;
use std::io::Cursor;

use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object, Triple};
use rudof_rdf::rdf_core::{BuildRDF, NeighsRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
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
            base: base.to_owned(),
            error: e.to_string(),
        })?;
        Ok(Self::with_base(base))
    }

    /// Creates a parser for a document at `base`.
    #[must_use]
    pub fn with_base(base: IriS) -> Self {
        JsonLdHtmlParser {
            base,
            fragment: None,
            extract_all_scripts: true,
        }
    }

    /// Reads only the script element with this `id`, as a fragment of the document URL does.
    #[must_use]
    pub fn with_fragment(mut self, fragment: &str) -> Self {
        self.fragment = Some(fragment.to_owned());
        self
    }

    /// With `false`, reads only the first JSON-LD script element.
    #[must_use]
    pub fn with_extract_all_scripts(mut self, extract_all_scripts: bool) -> Self {
        self.extract_all_scripts = extract_all_scripts;
        self
    }

    /// Returns the JSON-LD of `html`, with the HTML content algorithms of JSON-LD 1.1.
    pub fn extract(&self, html: &str) -> Result<ExtractedJsonLd, JsonLdError> {
        html::extract(html, &self.base, self.fragment.as_deref(), self.extract_all_scripts)
    }

    /// Adds the RDF triples of the JSON-LD in `html` to `rdf`.
    ///
    /// The blank nodes of the JSON-LD become new blank nodes of `rdf`, from
    /// [`BuildRDF::add_bnode`], so that they do not clash with the blank nodes in `rdf`.
    pub fn parse_into<R: BuildRDF>(&self, html: &str, rdf: &mut R) -> Result<(), JsonLdError> {
        let extracted = self.extract(html)?;
        copy_dataset(&to_rdf(&extracted)?, rdf)
    }

    /// Returns a new in-memory graph with the RDF triples of the JSON-LD in `html`.
    pub fn parse(&self, html: &str) -> Result<OxigraphInMemory, JsonLdError> {
        let mut graph = OxigraphInMemory::empty();
        self.parse_into(html, &mut graph)?;
        Ok(graph)
    }
}

/// The RDF of the extracted JSON-LD, read with the JSON-LD reader of `rudof_rdf`.
fn to_rdf(extracted: &ExtractedJsonLd) -> Result<OxigraphInMemory, JsonLdError> {
    let json = extracted.document.to_string();
    OxigraphInMemory::from_reader(
        &mut Cursor::new(json.into_bytes()),
        "JSON-LD in HTML",
        &RDFFormat::JsonLd,
        Some(extracted.base.as_str()),
        &ReaderMode::Strict,
    )
    .map_err(|e| JsonLdError::InvalidJsonLd(e.to_string()))
}

/// Adds the graphs of `dataset` to `rdf`, with a new blank node for each blank node.
fn copy_dataset<R: BuildRDF>(dataset: &OxigraphInMemory, rdf: &mut R) -> Result<(), JsonLdError> {
    let rdf_error = |e: String| JsonLdError::Rdf(e);
    let mut blank_nodes: HashMap<String, R::Subject> = HashMap::new();
    let mut blank_node = |label: String, rdf: &mut R| -> Result<R::Subject, JsonLdError> {
        if let Some(node) = blank_nodes.get(&label) {
            return Ok(node.clone());
        }
        let node: R::Subject = rdf.add_bnode().map_err(|e| rdf_error(e.to_string()))?.into();
        blank_nodes.insert(label, node.clone());
        Ok(node)
    };
    let named = dataset
        .graph_names()
        .into_iter()
        .map(|name| (Some(name), dataset.named_graph(name)));
    for (name, graph) in std::iter::once((None, Some(dataset.clone()))).chain(named) {
        let name = match name.map(|name| IriOrBlankNode::from(name.clone())) {
            None => None,
            Some(IriOrBlankNode::Iri(iri)) => Some(iri.into()),
            Some(IriOrBlankNode::BlankNode(label)) => Some(blank_node(label, rdf)?),
        };
        let Some(graph) = graph else { continue };
        for triple in graph.triples().map_err(|e| rdf_error(e.to_string()))? {
            let (subject, predicate, object) = triple.into_components();
            let subject: IriOrBlankNode = subject.into();
            let subject: R::Subject = match subject {
                IriOrBlankNode::Iri(iri) => iri.into(),
                IriOrBlankNode::BlankNode(label) => blank_node(label, rdf)?,
            };
            let predicate: IriS = predicate.into();
            let object: Object = object
                .try_into()
                .map_err(|_| rdf_error("an unexpected object".to_owned()))?;
            let object: R::Term = match object {
                Object::Iri(iri) => iri.into(),
                Object::BlankNode(label) => blank_node(label, rdf)?.into(),
                Object::Literal(literal) => {
                    let literal: R::Literal = literal.into();
                    literal.into()
                },
                Object::Triple { .. } => {
                    return Err(JsonLdError::InvalidJsonLd("triple terms are not supported".to_owned()));
                },
            };
            match &name {
                None => rdf.add_triple(subject, predicate, object),
                Some(name) => rdf.add_triple_in_graph(name.clone(), subject, predicate, object),
            }
            .map_err(|e| rdf_error(e.to_string()))?;
        }
    }
    Ok(())
}

// Compiles and runs the Rust examples of the README with `cargo test`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_graphs_are_kept() {
        let html = r##"<script type="application/ld+json">
          {"@context": {"@vocab": "http://schema.org/"}, "@id": "_:g", "name": "People",
           "@graph": [{"@id": "#alice", "name": "Alice"}]}
        </script>"##;
        let dataset = JsonLdHtmlParser::new("http://example.org/")
            .unwrap()
            .parse(html)
            .unwrap();
        let names = dataset.graph_names();
        assert_eq!((dataset.len(), names.len()), (1, 1));
        let graph = dataset.named_graph(names[0]).unwrap();
        assert_eq!(graph.triples().unwrap().next().unwrap().object.to_string(), "\"Alice\"");
        // The name of the graph is the node that the default graph describes
        assert_eq!(dataset.triples().unwrap().next().unwrap().subject, *names[0]);
    }
}

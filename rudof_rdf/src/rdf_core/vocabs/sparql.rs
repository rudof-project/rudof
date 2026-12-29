use crate::rdf_core::vocabs::RdfVocabulary;

/// The namespace of the SPARQL functions and operators, as `sparql:isTriple`.
///
/// SHACL 1.2 node expressions use them.
pub struct SparqlVocab;

impl RdfVocabulary for SparqlVocab {
    const BASE: &'static str = "http://www.w3.org/ns/sparql#";
}

use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::SingleIriOrBlankNodePropertyParser;
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{FocusRDF, RDFError};

pub(crate) fn group<RDF: FocusRDF>() -> impl RDFNodeParse<RDF, Output = Object> {
    SingleIriOrBlankNodePropertyParser::new(ShaclVocab::sh_group()).flat_map(|group| {
        Ok::<_, RDFError>(match group {
            IriOrBlankNode::Iri(iri) => Object::Iri(iri),
            IriOrBlankNode::BlankNode(id) => Object::BlankNode(id),
        })
    })
}

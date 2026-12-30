use crate::ast::ASTComponent;
use crate::rdf::parsers::utils::{list_or_term, parse_components_for_iri, terms_as_nodes};
use rudof_rdf::rdf_core::FocusRDF;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::sync::Arc;

pub(crate) fn class<RDF: FocusRDF>(budget: Arc<ParseBudget>) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    parse_components_for_iri(
        ShaclVocab::sh_class(),
        list_or_term(budget).flat_map(|classes| Ok(ASTComponent::Class(terms_as_nodes::<RDF>(classes)?))),
    )
}

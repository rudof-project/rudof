use crate::ast::ASTComponent;
use crate::rdf::parsers::utils::{list_or_term, parse_components_for_iri, terms_as_iris};
use prefixmap::IriRef;
use rudof_rdf::rdf_core::FocusRDF;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::sync::Arc;

pub(crate) fn datatype<RDF: FocusRDF>(budget: Arc<ParseBudget>) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    parse_components_for_iri(
        ShaclVocab::sh_datatype(),
        list_or_term(budget).flat_map(|datatypes| {
            let datatypes = terms_as_iris::<RDF>(datatypes)?;
            Ok(ASTComponent::Datatype(datatypes.into_iter().map(IriRef::iri).collect()))
        }),
    )
}

use crate::ast::ASTComponent;
use crate::rdf::parsers::utils::{list_with_budget, parse_components_for_iri};
use crate::types::LanguageRange;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::literal::Literal;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::sync::Arc;

pub(crate) fn language_in<RDF: FocusRDF>(
    budget: Arc<ParseBudget>,
) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    parse_components_for_iri(
        ShaclVocab::sh_language_in(),
        list_with_budget(budget).flat_map(cnv_language_in_list::<RDF>),
    )
}

fn cnv_language_in_list<RDF: FocusRDF>(terms: Vec<RDF::Term>) -> Result<ASTComponent, RDFError> {
    let ranges = terms.iter().filter_map(|term| {
        let literal = RDF::term_as_literal(term).ok();
        if literal.is_none() {
            tracing::warn!("sh:languageIn has a value that is not a string, so it matches no language: {term}");
        }
        literal.map(|literal| LanguageRange::new(literal.lexical_form()))
    });
    Ok(ASTComponent::LanguageIn(ranges.collect()))
}

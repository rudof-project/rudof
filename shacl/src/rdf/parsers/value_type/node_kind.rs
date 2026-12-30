use crate::ast::ASTComponent;
use crate::rdf::error::ShaclParserError;
use crate::rdf::parsers::utils::list_or_term;
use crate::types::NodeKind;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::Iri;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{FocusRDF, Rdf};
use std::sync::Arc;

pub(crate) fn node_kind<RDF: FocusRDF>(budget: Arc<ParseBudget>) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    list_or_term(budget)
        .map(|kinds| {
            let kinds: Result<Vec<_>, _> = kinds.into_iter().map(term_to_node_kind::<RDF>).collect();
            kinds.ok().map(ASTComponent::NodeKind)
        })
        .map_property(ShaclVocab::sh_node_kind())
        // A value that is not a node kind is no constraint
        .map(|components| components.into_iter().flatten().collect())
}

fn term_to_node_kind<RDF: Rdf>(term: RDF::Term) -> Result<NodeKind, ShaclParserError> {
    let term_name = term.to_string();
    let result_iri: Result<RDF::IRI, ShaclParserError> = <RDF::Term as TryInto<RDF::IRI>>::try_into(term)
        .map_err(|_| ShaclParserError::ExpectedNodeKind(term_name.clone()));
    match result_iri?.as_str() {
        ShaclVocab::SH_IRI => Ok(NodeKind::Iri),
        ShaclVocab::SH_LITERAL => Ok(NodeKind::Lit),
        ShaclVocab::SH_BLANK_NODE => Ok(NodeKind::BNode),
        ShaclVocab::SH_BLANK_NODE_OR_IRI => Ok(NodeKind::BNodeOrIri),
        ShaclVocab::SH_BLANK_NODE_OR_LITERAL => Ok(NodeKind::BNodeOrLit),
        ShaclVocab::SH_IRI_OR_LITERAL => Ok(NodeKind::IriOrLit),
        ShaclVocab::SH_TRIPLE_TERM => Ok(NodeKind::TripleTerm),
        _ => Err(ShaclParserError::UnknownNodeKind(term_name)),
    }
}

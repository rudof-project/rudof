use super::paths_component;
use crate::ast::ASTComponent;
use rudof_rdf::rdf_core::FocusRDF;
use rudof_rdf::rdf_core::parser::rdf_node_parser::RDFNodeParse;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::sync::Arc;

/// https://www.w3.org/TR/shacl12-core/#SubsetOfConstraintComponent
pub(crate) fn subset_of<RDF: FocusRDF>(budget: Arc<ParseBudget>) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    paths_component(ShaclVocab::sh_subset_of(), ASTComponent::SubsetOf, budget)
}

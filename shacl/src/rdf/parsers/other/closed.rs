use crate::ast::ASTComponent;
use crate::rdf::parsers::utils::list_with_budget;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    ApplyRdfParser, ParseBudget, SingleBoolPropertyParser,
};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::Iri;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::collections::HashSet;
use std::sync::Arc;

pub(crate) fn closed<RDF: FocusRDF>(budget: Arc<ParseBudget>) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    closed_value().then(move |maybe_closed| {
        ignored_properties(budget.clone()).map(move |is| {
            maybe_closed.map_or(vec![], |(is_closed, by_types)| {
                vec![ASTComponent::Closed {
                    is_closed,
                    by_types,
                    ignored_properties: is,
                }]
            })
        })
    })
}

/// Whether the shape is closed, and whether it is `sh:closed sh:ByTypes`.
fn closed_value<RDF: FocusRDF>() -> impl RDFNodeParse<RDF, Output = Option<(bool, bool)>> {
    ApplyRdfParser::new(move |rdf: &mut RDF| {
        let focus = rdf.get_focus().cloned().ok_or(RDFError::NoFocusNodeError)?;
        let by_types: RDF::Term = ShaclVocab::sh_by_types().into();
        if rdf.objects_for(&focus, &ShaclVocab::sh_closed().into())? == HashSet::from([by_types]) {
            return Ok(Some((true, true)));
        }
        let closed = SingleBoolPropertyParser::new(ShaclVocab::sh_closed())
            .optional()
            .parse_focused(rdf)?;
        Ok(closed.map(|is_closed| (is_closed, false)))
    })
}

fn ignored_properties<RDF: FocusRDF>(budget: Arc<ParseBudget>) -> impl RDFNodeParse<RDF, Output = HashSet<IriS>> {
    list_with_budget(budget)
        .map_property(ShaclVocab::sh_ignored_properties())
        .flat_map(|lists| {
            let mut hs = HashSet::new();
            for v in lists.into_iter().flatten() {
                if let Ok(iri) = RDF::term_as_iri(&v) {
                    let iri: RDF::IRI = iri;
                    let iri_string = iri.as_str();
                    let iri_s = IriS::new_unchecked(iri_string);
                    hs.insert(iri_s);
                } else {
                    return Err(RDFError::ExpectedIRIError { term: v.to_string() });
                }
            }
            Ok(hs)
        })
}

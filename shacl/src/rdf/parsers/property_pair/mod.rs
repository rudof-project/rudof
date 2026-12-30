mod disjoint;
mod equals;
mod less_than;
mod less_than_or_equals;
mod subset_of;

pub(crate) use disjoint::disjoint;
pub(crate) use equals::equals;
pub(crate) use less_than::less_than;
pub(crate) use less_than_or_equals::less_than_or_equals;
pub(crate) use subset_of::subset_of;

use crate::ast::ASTComponent;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::RDFNodeParse;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{ApplyRdfParser, ParseBudget, ShaclPathParser};
use rudof_rdf::rdf_core::{FocusRDF, RDFError, SHACLPath};
use std::sync::Arc;

/// Parses the values of `property`, which are paths, as components.
fn paths_component<RDF: FocusRDF>(
    property: IriS,
    component: fn(SHACLPath) -> ASTComponent,
    budget: Arc<ParseBudget>,
) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    ApplyRdfParser::new(move |rdf: &mut RDF| {
        let focus = rdf.get_focus().cloned().ok_or(RDFError::NoFocusNodeError)?;
        let values = rdf.objects_for(&focus, &property.clone().into())?;

        let mut components = Vec::new();
        for value in values {
            // Parsing a path moves the focus to the path node
            let path = ShaclPathParser::with_budget(value, budget.clone()).parse_focused(rdf)?;
            components.push(component(path));
        }

        // The component parsers run in sequence over the same focus node, so the
        // focus must be restored for the ones that come after this parser
        rdf.set_focus(&focus);
        Ok(components)
    })
}

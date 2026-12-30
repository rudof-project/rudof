use crate::ast::ASTNodeShape;
use crate::constraint_components::Declared;
use crate::rdf::parsers::annotations::annotations;
use crate::rdf::parsers::components::components;
use crate::rdf::parsers::non_shape::{conditions, description, message, name};
use crate::rdf::parsers::{property, severity, targets};
use rudof_rdf::rdf_core::FocusRDF;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    NonEmptyValuesPropertyParser, ObjectParser, ParseBudget, SuccessParser,
};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::sync::Arc;

pub(crate) fn node_shape<RDF: FocusRDF>(
    budget: Arc<ParseBudget>,
    custom: Declared,
) -> impl RDFNodeParse<RDF, Output = ASTNodeShape> {
    NonEmptyValuesPropertyParser::new(ShaclVocab::sh_path()).not().with(
        ObjectParser::new()
            .then(move |t| SuccessParser::new(ASTNodeShape::new(t)))
            .then(|ns| {
                severity()
                    .optional()
                    .flat_map(move |sev| Ok(ns.clone().with_severity(sev)))
            })
            .then(|ns| {
                message()
                    .optional()
                    .flat_map(move |msg| Ok(ns.clone().with_message(msg)))
            })
            .then(|ns| name().optional().flat_map(move |name| Ok(ns.clone().with_name(name))))
            .then(|ns| {
                description()
                    .optional()
                    .flat_map(move |desc| Ok(ns.clone().with_description(desc)))
            })
            .then(|ns| conditions().flat_map(move |cs| Ok(ns.clone().with_conditions(cs))))
            .then({
                let budget = budget.clone();
                move |ns| targets(budget.clone()).flat_map(move |ts| Ok(ns.clone().with_targets(ts)))
            })
            .then(move |ns| {
                let budget = budget.clone();
                let custom = custom.clone();
                property()
                    .flat_map(move |ps| Ok(ns.clone().with_property_shapes(ps)))
                    .then(move |ns_with_ps| {
                        let ns_with_ps = ns_with_ps.clone();
                        let budget = budget.clone();
                        components(budget.clone(), custom.clone()).then(move |cs| {
                            let shape = ns_with_ps.clone().with_components(cs.clone());
                            annotations(cs, shape.property_shapes().to_vec(), budget.clone())
                                .flat_map(move |annotations| Ok(shape.clone().with_annotations(annotations)))
                        })
                    })
            }),
    )
}

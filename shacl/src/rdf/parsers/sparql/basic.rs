use crate::ast::ASTComponent;
use crate::rdf::parsers::non_shape::message;
use crate::rdf::parsers::{prefixes, severity};
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    SingleBoolPropertyParser, SingleStringPropertyParser, SortedValuesPropertyParser,
};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::marker::PhantomData;

struct BasicSparqlConstraintParser<RDF>(PhantomData<RDF>);

impl<RDF: FocusRDF> RDFNodeParse<RDF> for BasicSparqlConstraintParser<RDF> {
    type Output = Vec<ASTComponent>;

    fn parse_focused(&self, rdf: &mut RDF) -> Result<Self::Output, RDFError> {
        let fshape = rdf.get_focus().ok_or(RDFError::NoFocusNodeError)?.clone();

        let constraint_nodes = SortedValuesPropertyParser::new(ShaclVocab::sh_sparql()).parse_focused(rdf)?;

        let mut result = Vec::new();

        for node in constraint_nodes {
            rdf.set_focus(&node);

            let select = SingleStringPropertyParser::new(ShaclVocab::sh_select()).parse_focused(rdf)?;

            let message = message().optional().parse_focused(rdf)?;

            let severity = severity().optional().parse_focused(rdf)?;

            let deactivated = SingleBoolPropertyParser::new(ShaclVocab::sh_deactivated())
                .optional()
                .parse_focused(rdf)?;

            let prefixes = prefixes().parse_focused(rdf)?;

            result.push(ASTComponent::BasicSparql {
                prefixes,
                deactivated,
                select,
                message,
                severity,
            })
        }

        rdf.set_focus(&fshape);
        Ok(result)
    }
}

pub(crate) fn basic_sparql<RDF: FocusRDF>() -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    BasicSparqlConstraintParser(PhantomData)
}

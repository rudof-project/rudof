use crate::ast::ASTNodeExpr;
use crate::rdf::parsers::node_expr::{Neighs, expr_list, node_expr_from_term, single, to_object};
use crate::sparql_functions::SparqlFunction;
use rudof_rdf::rdf_core::parser::rdf_node_parser::RDFNodeParse;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::NeighborhoodParser;
use rudof_rdf::rdf_core::term::{Iri, Object};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfVocabulary, SparqlVocab};
use rudof_rdf::rdf_core::{FocusRDF, RDFError};

/// `[ sparql:plus ( 1 2 ) ]`, or `[ sparql:abs 1 ]` for one argument.
pub(crate) fn sparql_function<RDF: FocusRDF>(
    neighs: &Neighs<RDF>,
    rdf: &mut RDF,
    term: &RDF::Term,
    depth: usize,
    steps: &mut usize,
) -> Result<Option<ASTNodeExpr>, RDFError> {
    let Some(iri) = neighs.keys().find(|iri| iri.as_str().starts_with(SparqlVocab::BASE)) else {
        return Ok(None);
    };
    let iri = iri.as_str().to_owned();
    if neighs.len() > 1 {
        return Err(RDFError::DefaultError {
            msg: format!("{term} has a SPARQL function and other properties"),
        });
    }
    let function = SparqlFunction::from_iri(&iri).ok_or_else(|| RDFError::DefaultError {
        msg: format!("{iri} is not a known SPARQL function"),
    })?;
    let property = function.iri();
    let Some(value) = single::<RDF>(neighs, &property)? else {
        return Ok(None);
    };
    let arguments = if is_list(&value, rdf)? {
        expr_list(&value, rdf, depth, steps)?
    } else {
        vec![node_expr_from_term(&value, rdf, depth, steps)?]
    };
    if !function.accepts(arguments.len()) {
        return Err(RDFError::DefaultError {
            msg: format!("{function} does not have a form with {} arguments", arguments.len()),
        });
    }
    Ok(Some(ASTNodeExpr::Function { function, arguments }))
}

fn is_list<RDF: FocusRDF>(term: &RDF::Term, rdf: &mut RDF) -> Result<bool, RDFError> {
    match to_object::<RDF>(term)? {
        Object::Iri(iri) => Ok(iri == RdfVocab::rdf_nil()),
        Object::BlankNode(_) => {
            rdf.set_focus(term);
            let neighs: Neighs<RDF> = NeighborhoodParser::new().parse_focused(rdf)?;
            let first: RDF::IRI = RdfVocab::rdf_first().into();
            Ok(neighs.contains_key(&first))
        },
        Object::Literal(_) | Object::Triple { .. } => Ok(false),
    }
}

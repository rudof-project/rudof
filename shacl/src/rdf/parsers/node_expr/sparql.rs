//! The node expressions of SHACL-SPARQL: `sh:select` and `sh:sparqlExpr`.

use crate::ast::ASTNodeExpr;
use crate::rdf::parsers::collect_prefixes;
use crate::rdf::parsers::node_expr::{Neighs, single};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::utils::term_to_string;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::collections::HashSet;

pub(crate) fn select<RDF: FocusRDF>(
    neighs: &Neighs<RDF>,
    rdf: &mut RDF,
    term: &RDF::Term,
    _: usize,
    _: &mut usize,
) -> Result<Option<ASTNodeExpr>, RDFError> {
    sparql_text::<RDF>(neighs, &ShaclVocab::sh_select())?
        .map(|query| {
            let prefixes = prefixes::<RDF>(neighs, rdf, term)?;
            Ok(ASTNodeExpr::Select { query, prefixes })
        })
        .transpose()
}

pub(crate) fn sparql_expr<RDF: FocusRDF>(
    neighs: &Neighs<RDF>,
    rdf: &mut RDF,
    term: &RDF::Term,
    _: usize,
    _: &mut usize,
) -> Result<Option<ASTNodeExpr>, RDFError> {
    sparql_text::<RDF>(neighs, &ShaclVocab::sh_sparql_expr())?
        .map(|expr| {
            let prefixes = prefixes::<RDF>(neighs, rdf, term)?;
            Ok(ASTNodeExpr::SparqlExpr { expr, prefixes })
        })
        .transpose()
}

/// The string that `property` holds, if the expression has it.
fn sparql_text<RDF: FocusRDF>(neighs: &Neighs<RDF>, property: &IriS) -> Result<Option<String>, RDFError> {
    single::<RDF>(neighs, property)?
        .map(|term| term_to_string::<RDF>(&term))
        .transpose()
}

/// The prefixes that the single value of `sh:prefixes` declares, if any.
fn prefixes<RDF: FocusRDF>(neighs: &Neighs<RDF>, rdf: &mut RDF, term: &RDF::Term) -> Result<PrefixMap, RDFError> {
    let mut prefixes = PrefixMap::new();
    if let Some(node) = single::<RDF>(neighs, &ShaclVocab::sh_prefixes())? {
        collect_prefixes(rdf, &node, &mut prefixes, &mut HashSet::new());
        rdf.set_focus(term);
    }
    Ok(prefixes)
}

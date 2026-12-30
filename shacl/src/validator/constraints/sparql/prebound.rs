//! The queries with pre-bound variables.
//!
//! A store in memory pre-binds the variables itself, also to blank nodes. An endpoint gets a query
//! that has the values.

use oxrdf::Term;
use rudof_rdf::rdf_core::query::{QueryRDF, QuerySolutions, prebind_query};

pub(crate) fn select_prebound<RDF: QueryRDF>(
    store: &RDF,
    query: &str,
    bindings: &[(&str, &RDF::Term)],
) -> Result<QuerySolutions<RDF>, String> {
    match store.query_select_prebound(query, bindings) {
        Some(solutions) => solutions,
        None => store.query_select(&with_values::<RDF>(query, bindings)?),
    }
    .map_err(|e| e.to_string())
}

pub(crate) fn ask_prebound<RDF: QueryRDF>(
    store: &RDF,
    query: &str,
    bindings: &[(&str, &RDF::Term)],
) -> Result<bool, String> {
    match store.query_ask_prebound(query, bindings) {
        Some(answer) => answer,
        None => store.query_ask(&with_values::<RDF>(query, bindings)?),
    }
    .map_err(|e| e.to_string())
}

fn with_values<RDF: QueryRDF>(query: &str, bindings: &[(&str, &RDF::Term)]) -> Result<String, String> {
    let bindings: Vec<(&str, Term)> = bindings
        .iter()
        .map(|(name, term)| Ok((*name, RDF::term_as_object(term).map_err(|e| e.to_string())?.into())))
        .collect::<Result<_, String>>()?;
    prebind_query(query, &bindings).map_err(|e| e.to_string())
}

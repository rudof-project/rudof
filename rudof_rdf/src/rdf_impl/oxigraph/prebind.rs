use crate::rdf_core::query::prebinding::{
    PrebindingError, insert_values, is_triples_block, prebound_variable, values_pattern,
};
use oxigraph::sparql::SparqlEvaluator;
use oxrdf::{NamedNode, Term, Variable};
use spargebra::Query;
use spargebra::algebra::{Expression, Function, GraphPattern};
use std::mem::take;

/// Puts the values of some variables in the algebra of `query`, as SHACL-SPARQL defines. Only the
/// result can evaluate the query, because it has the blank nodes of the values.
///
/// The triple patterns are in a `LATERAL` after the values, so the store looks for the values in its
/// indexes. The evaluation of a subquery in a `LATERAL` is not reliable.
///
/// # Arguments
///
/// * `query` - The query
/// * `bindings` - The name of each variable, without `?` or `$`, and its term
pub fn prebind(query: &mut Query, bindings: &[(&str, &Term)]) -> Result<SparqlEvaluator, PrebindingError> {
    let bindings: Vec<_> = bindings
        .iter()
        .map(|(name, term)| Ok((prebound_variable(name)?, *term)))
        .collect::<Result<_, PrebindingError>>()?;

    // Only a function can return a given blank node
    let function =
        |variable: &Variable| NamedNode::new_unchecked(format!("urn:x-rudof:prebound:{}", variable.as_str()));
    let mut evaluator = SparqlEvaluator::new();
    for (variable, term) in values_pattern(&bindings).1 {
        let term = term.clone();
        evaluator = evaluator.with_custom_function(function(&variable), move |_| Some(term.clone()));
    }
    let values_of = |bindings: &[_]| {
        let (mut values, blank_nodes) = values_pattern(bindings);
        for (variable, _) in blank_nodes {
            values = GraphPattern::Extend {
                inner: Box::new(values),
                expression: Expression::FunctionCall(Function::Custom(function(&variable)), Vec::new()),
                variable,
            };
        }
        values
    };
    insert_values(query, &bindings, |pattern, bindings| {
        let (left, right) = (Box::new(values_of(bindings)), Box::new(pattern));
        if is_triples_block(&right) {
            GraphPattern::Lateral { left, right }
        } else {
            GraphPattern::Join { left, right }
        }
    });
    // The template can have a variable that the pattern does not give
    if let Query::Construct { pattern, .. } = query
        && !bindings.is_empty()
    {
        *pattern = GraphPattern::Join {
            left: Box::new(values_of(&bindings)),
            right: Box::new(take(pattern)),
        };
    }
    Ok(evaluator)
}

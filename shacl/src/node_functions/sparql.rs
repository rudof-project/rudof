//! The calls from SPARQL queries to the functions with list parameters.
//!
//! See <https://www.w3.org/TR/shacl12-sparql/#sparql-functions>.

use crate::error::ValidationError;
use crate::ir::{IRNodeExpr, IRSchema};
use crate::node_functions::evaluation::Nested;
use crate::node_functions::{FunctionKind, NodeFunction, Scope};
use crate::validator::RecursionSemantics;
use crate::validator::engine::NativeEngine;
use oxrdf::{NamedNode, Term};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::vocabs::ShaclNodeExprVocab;
use rudof_rdf::rdf_impl::{OxigraphInMemory, QueryFunctions};
use std::sync::Arc;

/// The SPARQL functions that the shapes graph declares.
pub(crate) fn query_functions(ir: &IRSchema) -> QueryFunctions {
    let mut functions = QueryFunctions::default();
    let declared: Vec<_> = list_functions(ir).collect();
    if declared.is_empty() {
        return functions;
    }
    let schema = Arc::new(ir.clone());
    for (iri, function) in declared {
        let (schema, name) = (schema.clone(), iri.clone());
        functions = functions.with_function(iri.as_str(), optional(function), move |graph, arguments| {
            call(&schema, &name, graph, arguments)
        });
    }
    functions
}

/// Gives the functions of the shapes graph to `graph`, the data in memory. The functions read the
/// data, so another store, such as an endpoint, cannot have them.
pub(crate) fn register_query_functions(
    graph: Option<&mut OxigraphInMemory>,
    ir: &IRSchema,
) -> Result<(), ValidationError> {
    if let Some(graph) = graph {
        graph.set_query_functions(query_functions(ir));
        return Ok(());
    }
    match ir.function_called_in_query() {
        Some(iri) => Err(ValidationError::FunctionNeedsMemory(iri.to_string())),
        None => Ok(()),
    }
}

fn list_functions(ir: &IRSchema) -> impl Iterator<Item = (&IriS, &NodeFunction<IRNodeExpr>)> {
    ir.node_functions()
        .filter(|(_, function)| function.kind == FunctionKind::List)
}

/// Whether each argument is optional, from the parameters `shnex:arg0`, `shnex:arg1`...
fn optional<E>(function: &NodeFunction<E>) -> Vec<bool> {
    let namespace = ShaclNodeExprVocab::shnex_arg();
    let mut optional = Vec::new();
    for parameter in function.parameters.iter().filter(|parameter| parameter.optional) {
        let position = parameter.path.as_str().strip_prefix(namespace.as_str());
        let Some(position) = position.and_then(|i| i.parse::<u8>().ok()) else {
            continue;
        };
        let position = usize::from(position);
        optional.resize(optional.len().max(position + 1), false);
        optional[position] = true;
    }
    optional
}

/// The only output node of the function. Another number of nodes and a failure are errors of SPARQL.
fn call(ir: &IRSchema, iri: &IriS, graph: &OxigraphInMemory, arguments: &[Option<Term>]) -> Option<Term> {
    let function = ir.node_function(iri)?;
    let _nested = Nested::enter_from_query()?;
    let scope = Scope::with_values(arguments.to_vec());
    // A query has no focus node. The specification uses the function
    let focus = Term::from(NamedNode::new_unchecked(iri.as_str()));
    let mut engine = NativeEngine::new(RecursionSemantics::default());
    match crate::with_stack(|| function.body.evaluate(graph, &focus, &scope, &mut engine, ir)) {
        Ok(mut nodes) if nodes.len() == 1 => nodes.pop(),
        Ok(nodes) => {
            tracing::debug!(
                "The function {iri} has {} output nodes in a query, not one",
                nodes.len()
            );
            None
        },
        Err(e) => {
            tracing::debug!("The function {iri} failed in a query: {e}");
            None
        },
    }
}

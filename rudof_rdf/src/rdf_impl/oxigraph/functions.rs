//! SPARQL functions that a program adds to a graph in memory.

use crate::rdf_core::query::algebra::{AlgebraVisitor, visit};
use crate::rdf_impl::OxigraphInMemory;
use oxigraph::sparql::SparqlEvaluator;
use oxrdf::vocab::xsd;
use oxrdf::{NamedNode, NamedNodeRef, Term};
use spargebra::algebra::{Expression, Function};
use spargebra::{Query, SparqlParser};
use std::collections::{BTreeMap, BTreeSet};
use std::mem::replace;
use std::sync::Arc;

/// Stands for an optional argument without a value. The engine does not call a function if one of
/// its arguments has an error.
const UNBOUND: NamedNodeRef<'_> = NamedNodeRef::new_unchecked("urn:x-rudof:unbound");

type Evaluate = dyn Fn(&OxigraphInMemory, &[Option<Term>]) -> Option<Term> + Send + Sync;

/// A SPARQL function. The result `None` is an error of SPARQL.
#[derive(Clone)]
struct QueryFunction {
    /// Whether each argument is optional. The other arguments are not.
    optional: Vec<bool>,
    evaluate: Arc<Evaluate>,
}

/// The SPARQL functions of a graph, by their IRI.
#[derive(Clone, Default)]
pub struct QueryFunctions {
    functions: BTreeMap<String, QueryFunction>,
}

impl QueryFunctions {
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }

    /// Adds a function. The functions of SPARQL, such as `xsd:integer`, do not change.
    ///
    /// # Arguments
    ///
    /// * `iri` - The name of the function in a query
    /// * `optional` - Whether each argument is optional. If an optional argument has an error, the
    ///   function gets `None`. If another argument has an error, the call is an error. A blank node is
    ///   always an error, because SHACL does not accept it.
    /// * `evaluate` - The value for a graph and some arguments. `None` is an error of SPARQL.
    #[must_use]
    pub fn with_function(
        mut self,
        iri: &str,
        optional: Vec<bool>,
        evaluate: impl Fn(&OxigraphInMemory, &[Option<Term>]) -> Option<Term> + Send + Sync + 'static,
    ) -> Self {
        if !is_cast(iri) {
            let evaluate = Arc::new(evaluate);
            self.functions
                .insert(iri.to_owned(), QueryFunction { optional, evaluate });
        }
        self
    }

    /// Adds to `evaluator` the functions that `query` calls, for `graph`. The query changes, so the
    /// evaluator can run only the new one.
    pub fn register(
        &self,
        query: &mut Query,
        graph: &OxigraphInMemory,
        mut evaluator: SparqlEvaluator,
    ) -> SparqlEvaluator {
        if self.is_empty() {
            return evaluator;
        }
        let mut called = BTreeSet::new();
        let mut calls = Calls(|iri: &NamedNode, arguments: &mut Vec<Expression>| {
            let Some(function) = self.functions.get(iri.as_str()) else {
                return;
            };
            for (argument, _) in arguments.iter_mut().zip(&function.optional).filter(|(_, o)| **o) {
                let value = replace(argument, Expression::NamedNode(UNBOUND.into_owned()));
                *argument = Expression::Coalesce(vec![value, UNBOUND.into_owned().into()]);
            }
            called.insert(iri.clone());
        });
        visit(query, &mut calls);
        for iri in called {
            let evaluate = self.functions[iri.as_str()].evaluate.clone();
            let graph = graph.clone();
            evaluator = evaluator.with_custom_function(iri, move |arguments| {
                if arguments.iter().any(Term::is_blank_node) {
                    return None;
                }
                let arguments: Vec<_> = arguments
                    .iter()
                    .map(|argument| (*argument != Term::from(UNBOUND)).then(|| argument.clone()))
                    .collect();
                evaluate(&graph, &arguments)
            });
        }
        evaluator
    }
}

/// The IRIs of the functions that `query` calls, without the functions of SPARQL and the calls that
/// another service evaluates. A query that does not parse has none.
pub fn called_functions(query: &str) -> BTreeSet<String> {
    let mut called = BTreeSet::new();
    if let Ok(mut query) = SparqlParser::new().parse_query(query) {
        visit(
            &mut query,
            &mut Calls(|iri: &NamedNode, _: &mut Vec<Expression>| {
                called.insert(iri.as_str().to_owned());
            }),
        );
    }
    called
}

fn is_cast(iri: &str) -> bool {
    let namespace = xsd::STRING.as_str().trim_end_matches("string");
    iri.starts_with(namespace)
}

/// Gives each call to a function that is not a function of SPARQL.
struct Calls<F>(F);

impl<F: FnMut(&NamedNode, &mut Vec<Expression>)> AlgebraVisitor for Calls<F> {
    fn expression(&mut self, expression: &mut Expression) {
        if let Expression::FunctionCall(Function::Custom(iri), arguments) = expression
            && !is_cast(iri.as_str())
        {
            (self.0)(iri, arguments);
        }
    }
}

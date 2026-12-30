//! The execution of SPARQL rules.

use crate::ast::SparqlRuleQuery;
use oxigraph::model::{GraphName, NamedNode, Quad, Term, Triple, Variable};
use oxigraph::sparql::{QueryEvaluationError, QueryResults, SparqlEvaluator};
use oxigraph::store::Store;
use oxrdf::Graph;
use rudof_rdf::rdf_core::query::add_zero_length_paths;
use rudof_rdf::rdf_impl::OxigraphInMemory;
use spargebra::SparqlParser;
use spargebra::algebra::GraphPattern;
use spargebra::term::GroundTerm;

/// The named graph with the triples of the base graph.
const BASE_GRAPH: &str = "urn:graph:base";

/// The SPARQL dataset of a rule: the evaluation graph as the default graph, and the base graph
/// as the named graph `urn:graph:base`.
pub(crate) struct RuleStore {
    store: Store,
}

impl RuleStore {
    pub(crate) fn new(evaluation: &Graph, base: &Graph) -> Result<Self, String> {
        let store = Store::new().map_err(|e| e.to_string())?;
        let base_graph = GraphName::NamedNode(NamedNode::new_unchecked(BASE_GRAPH));
        let quad = |t: oxrdf::TripleRef<'_>, g: &GraphName| {
            Quad::new(
                t.subject.into_owned(),
                t.predicate.into_owned(),
                t.object.into_owned(),
                g.clone(),
            )
        };
        let quads = evaluation
            .iter()
            .map(|t| quad(t, &GraphName::DefaultGraph))
            .chain(base.iter().map(|t| quad(t, &base_graph)));
        let mut loader = store.bulk_loader();
        loader.load_quads(quads).map_err(|e| e.to_string())?;
        loader.commit().map_err(|e| e.to_string())?;
        Ok(Self { store })
    }

    /// The triples that the CONSTRUCT `query` produces with `$this` pre-bound to `focus`. `graph` is
    /// the evaluation graph with the functions that the query can call.
    pub(crate) fn construct(
        &self,
        query: &SparqlRuleQuery,
        focus: Option<&Term>,
        graph: &OxigraphInMemory,
    ) -> Result<Vec<Triple>, String> {
        let mut parsed = SparqlParser::new()
            .parse_query(&query.query)
            .map_err(|e| e.to_string())?;
        if !matches!(parsed, spargebra::Query::Construct { .. }) {
            return Err("the query of a SPARQL rule must be a CONSTRUCT query".to_owned());
        }
        add_zero_length_paths(&mut parsed);
        let mut substitutions: Vec<(Variable, Term)> = query
            .bindings
            .iter()
            .map(|(name, value)| (Variable::new_unchecked(name), value.clone().into()))
            .collect();
        if let Some(focus) = focus {
            substitutions.push((Variable::new_unchecked("this"), focus.clone()));
        }

        // oxigraph only substitutes the variables of the graph patterns. The others, such as
        // those that only appear in expressions, are bound by a VALUES clause joined with the pattern.
        let mut values: Vec<(Variable, GroundTerm)> = Vec::new();
        loop {
            let mut query = with_values(parsed.clone(), &values);
            let functions = graph.query_functions();
            let mut prepared = functions
                .register(&mut query, graph, SparqlEvaluator::new())
                .for_query(query);
            for (variable, term) in &substitutions {
                prepared = prepared.substitute_variable(variable.clone(), term.clone());
            }
            match prepared.on_store(&self.store).execute() {
                Ok(QueryResults::Graph(triples)) => {
                    return triples.map(|t| t.map_err(|e| e.to_string())).collect();
                },
                Ok(_) => return Err("the query of a SPARQL rule must be a CONSTRUCT query".to_owned()),
                Err(QueryEvaluationError::NotExistingSubstitutedVariable(variable)) => {
                    let Some(pos) = substitutions.iter().position(|(v, _)| *v == variable) else {
                        return Err(format!("cannot pre-bind the variable {variable}"));
                    };
                    let (variable, term) = substitutions.remove(pos);
                    let ground = GroundTerm::try_from(term)
                        .map_err(|()| format!("cannot pre-bind the variable {variable} to a blank node"))?;
                    values.push((variable, ground));
                },
                Err(e) => return Err(e.to_string()),
            }
        }
    }
}

/// `query`, with `VALUES` that binds `values` at the start of its `WHERE` clause.
fn with_values(query: spargebra::Query, values: &[(Variable, GroundTerm)]) -> spargebra::Query {
    match query {
        spargebra::Query::Construct {
            template,
            dataset,
            pattern,
            base_iri,
        } if !values.is_empty() => spargebra::Query::Construct {
            template,
            dataset,
            pattern: {
                let values = GraphPattern::Values {
                    variables: values.iter().map(|(v, _)| v.clone()).collect(),
                    bindings: vec![values.iter().map(|(_, t)| Some(t.clone())).collect()],
                };
                // The parser puts the WHERE clause of a CONSTRUCT query in a projection
                match pattern {
                    GraphPattern::Project { inner, variables } => GraphPattern::Project {
                        inner: Box::new(push_values(*inner, values)),
                        variables,
                    },
                    pattern => push_values(pattern, values),
                }
            },
            base_iri,
        },
        query => query,
    }
}

/// `pattern` with `values` first, as in `{ VALUES ... pattern }`, so that the expressions of
/// `pattern`, such as those of `BIND` and `FILTER`, see the values.
fn push_values(pattern: GraphPattern, values: GraphPattern) -> GraphPattern {
    match pattern {
        GraphPattern::Extend {
            inner,
            variable,
            expression,
        } => GraphPattern::Extend {
            inner: Box::new(push_values(*inner, values)),
            variable,
            expression,
        },
        GraphPattern::Filter { expr, inner } => GraphPattern::Filter {
            expr,
            inner: Box::new(push_values(*inner, values)),
        },
        GraphPattern::Join { left, right } => GraphPattern::Join {
            left: Box::new(push_values(*left, values)),
            right,
        },
        GraphPattern::LeftJoin {
            left,
            right,
            expression,
        } => GraphPattern::LeftJoin {
            left: Box::new(push_values(*left, values)),
            right,
            expression,
        },
        GraphPattern::Minus { left, right } => GraphPattern::Minus {
            left: Box::new(push_values(*left, values)),
            right,
        },
        pattern => GraphPattern::Join {
            left: Box::new(values),
            right: Box::new(pattern),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rudof_rdf::rdf_core::term::Object;

    #[test]
    fn binds_a_parameter_of_an_expression() {
        let mut g = Graph::new();
        let ex = |l: &str| NamedNode::new_unchecked(format!("http://example.com/{l}"));
        g.insert(&Triple::new(ex("m"), ex("meters"), oxrdf::Literal::from(2)));
        let store = RuleStore::new(&g, &g).unwrap();
        let query = SparqlRuleQuery {
            query: "CONSTRUCT { $this <http://example.com/feet> ?r } WHERE { $this <http://example.com/meters> ?v . BIND (?v * $k AS ?r) }".to_owned(),
            bindings: vec![("k".to_owned(), Object::try_from(oxrdf::Term::from(oxrdf::Literal::from(3))).unwrap())],
        };
        let triples = store
            .construct(&query, Some(&ex("m").into()), &OxigraphInMemory::new())
            .unwrap();
        assert_eq!(triples, vec![Triple::new(ex("m"), ex("feet"), oxrdf::Literal::from(6))]);
    }

    #[test]
    fn a_path_matches_a_term_that_is_not_in_the_graph() {
        let ex = |l: &str| NamedNode::new_unchecked(format!("http://example.com/{l}"));
        let store = RuleStore::new(&Graph::new(), &Graph::new()).unwrap();
        let query = SparqlRuleQuery {
            query: "CONSTRUCT { ?x a ?x } WHERE { ?x <http://example.com/p>* <http://example.com/a> }".to_owned(),
            bindings: Vec::new(),
        };
        let triples = store.construct(&query, None, &OxigraphInMemory::new()).unwrap();
        assert_eq!(triples, vec![Triple::new(ex("a"), oxrdf::vocab::rdf::TYPE, ex("a"))]);
    }
}

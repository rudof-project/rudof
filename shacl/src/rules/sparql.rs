//! The execution of SPARQL rules.

use crate::ast::SparqlRuleQuery;
use oxigraph::model::{GraphName, NamedNode, Quad, Term, Triple};
use oxigraph::sparql::QueryResults;
use oxigraph::store::Store;
use oxrdf::Graph;
use rudof_rdf::rdf_core::query::add_zero_length_paths;
use rudof_rdf::rdf_impl::{OxigraphInMemory, prebind};
use spargebra::SparqlParser;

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
        let values: Vec<(&str, Term)> = query
            .bindings
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone().into()))
            .collect();
        let mut bindings: Vec<_> = values.iter().map(|(name, value)| (*name, value)).collect();
        bindings.extend(focus.map(|focus| ("this", focus)));

        let evaluator = prebind(&mut parsed, &bindings).map_err(|e| e.to_string())?;
        let evaluator = graph.query_functions().register(&mut parsed, graph, evaluator);
        match evaluator.for_query(parsed).on_store(&self.store).execute() {
            Ok(QueryResults::Graph(triples)) => triples.map(|t| t.map_err(|e| e.to_string())).collect(),
            Ok(_) => Err("the query of a SPARQL rule must be a CONSTRUCT query".to_owned()),
            Err(e) => Err(e.to_string()),
        }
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

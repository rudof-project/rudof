use crate::engine::evaluator::eval_rule_set;
use crate::engine::graph::Graph;
use crate::engine::{EvalError, InferenceStrategy};
use crate::ir::RuleSetIR;
use crate::term::{Term, Triple};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::Triple as _;
use rudof_rdf::rdf_core::{BuildRDF, NeighsRDF, Rdf};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rdf_sink::RdfSink;

/// The triples that a rule set infers and that are not in the base graph.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InferenceGraph {
    triples: Vec<Triple>,
}

impl InferenceGraph {
    pub fn new(triples: Vec<Triple>) -> Self {
        InferenceGraph { triples }
    }

    pub fn triples(&self) -> impl Iterator<Item = &Triple> {
        self.triples.iter()
    }

    pub fn len(&self) -> usize {
        self.triples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.triples.is_empty()
    }

    /// Adds the inferred triples to a graph.
    pub fn add_to<B: BuildRDF>(&self, graph: &mut B) -> Result<(), EvalError> {
        for triple in &self.triples {
            let (s, p, o) = rdf_components::<B>(triple)?;
            graph
                .add_triple(s, p, o)
                .map_err(|e| EvalError::Output { msg: e.to_string() })?;
        }
        Ok(())
    }

    /// A new graph with the inferred triples.
    pub fn to_graph<B: BuildRDF>(&self) -> Result<B, EvalError> {
        let mut graph = B::empty();
        self.add_to(&mut graph)?;
        Ok(graph)
    }

    /// Sends the inferred triples to a sink. This does not call
    /// [`RdfSink::finish`], so more triples can follow.
    pub fn write_to(&self, sink: &mut dyn RdfSink) -> Result<(), EvalError> {
        for triple in &self.triples {
            let (s, p, o) = rdf_components::<OxigraphInMemory>(triple)?;
            sink.push(<OxigraphInMemory as Rdf>::Triple::new(s, p, o))
                .map_err(|e| EvalError::Output { msg: e.to_string() })?;
        }
        Ok(())
    }
}

type Components<R> = (<R as Rdf>::Subject, <R as Rdf>::IRI, <R as Rdf>::Term);

fn rdf_components<R: Rdf>(triple: &Triple) -> Result<Components<R>, EvalError> {
    let subject = R::Subject::try_from(Object::from(&triple.subject)).map_err(|_| EvalError::Output {
        msg: format!("{} can not be the subject of a triple", triple.subject),
    })?;
    let predicate = match &triple.predicate {
        Term::Iri(iri) => R::IRI::from(IriS::new_unchecked(iri)),
        other => {
            return Err(EvalError::Output {
                msg: format!("{other} can not be the predicate of a triple"),
            });
        },
    };
    let object = R::Term::from(Object::from(&triple.object));
    Ok((subject, predicate, object))
}

impl RuleSetIR {
    /// Applies the rule set to a base graph with the default strategy, and
    /// returns the inferred triples that are not in the base graph.
    pub fn infer<R: NeighsRDF>(&self, base: &R) -> Result<InferenceGraph, EvalError> {
        self.infer_with(base, InferenceStrategy::default())
    }

    /// Applies the rule set to a base graph with `strategy`.
    pub fn infer_with<R: NeighsRDF>(&self, base: &R, strategy: InferenceStrategy) -> Result<InferenceGraph, EvalError> {
        let InferenceStrategy::Naive = strategy;
        let mut g0 = Graph::default();
        let triples = base
            .triples()
            .map_err(|e| EvalError::BaseGraph { msg: e.to_string() })?;
        for t in triples {
            let (s, p, o) = t.into_components();
            let subject = to_term::<R>(R::Term::from(s))?;
            let predicate = Term::Iri(p.into().as_str().to_owned());
            let object = to_term::<R>(o)?;
            g0.insert(Triple::new(subject, predicate, object));
        }
        Ok(InferenceGraph::new(eval_rule_set(self, self.base(), &g0)))
    }
}

fn to_term<R: Rdf>(t: R::Term) -> Result<Term, EvalError> {
    let object: Object = t.try_into().map_err(|_| EvalError::BaseGraph {
        msg: "a term of the base graph is not an RDF term".to_owned(),
    })?;
    Ok(Term::from(&object))
}

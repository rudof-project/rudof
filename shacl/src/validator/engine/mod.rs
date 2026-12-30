pub(crate) mod focus_nodes_ops;
mod native;
#[cfg(test)]
mod shape_class_test;
#[cfg(feature = "sparql")]
mod sparql;
mod validate;
mod value_nodes_ops;
#[cfg(test)]
mod values_test;

use crate::ir::{IRComponent, IRPropertyShape, IRSchema, IRShape, ShapeLabelIdx};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::{HashMap, HashSet};

use crate::error::{NodeExprEvalError, ValidationError};
use crate::validator::RecursionSemantics;
use crate::validator::nodes::{FocusNodes, ValueNodes};
use crate::validator::report::ValidationOutcome;
use crate::validator::subgraph::SubgraphTracker;
pub use native::NativeEngine;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::{QueryRDF, QuerySolutions};
#[cfg(feature = "sparql")]
pub use sparql::SparqlEngine;
pub use validate::Validate;

pub trait Engine<S: NeighsRDF>: Send {
    /// Pre-builds internal indexes from the data graph for faster target resolution
    ///
    /// This should be called **once** before the validation loop starts
    fn build_indexes(&mut self, _store: &S) -> Result<(), ValidationError> {
        Ok(())
    }

    /// Creates a new engine instance that shares pre-built indexes and cache.
    ///
    /// This is used by the parallel validator to cheaply spin up per-shape
    /// engines without rebuilding expensive indexes for every thread.
    fn fork(&self) -> Box<dyn Engine<S>>;

    fn evaluate(
        &mut self,
        store: &S,
        shape: &IRShape,
        component: &IRComponent,
        value_nodes: &ValueNodes<S>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError>;

    /// If s is a shape in a shapes graph SG and s has value t for sh:targetNode
    /// in SG then { t } is a target from any data graph for s in SG.
    fn target_node(&self, store: &S, node: &Object) -> Result<FocusNodes<S>, ValidationError>;

    fn target_class(&self, store: &S, class: &Object) -> Result<FocusNodes<S>, ValidationError>;

    fn target_subject_of(&self, store: &S, predicate: &IriS) -> Result<FocusNodes<S>, ValidationError>;

    fn target_object_of(&self, store: &S, predicate: &IriS) -> Result<FocusNodes<S>, ValidationError>;

    fn implicit_target_class(&self, store: &S, shape: &Object) -> Result<FocusNodes<S>, ValidationError>;

    fn path(&self, store: &S, shape: &IRPropertyShape, focus_node: &S::Term) -> Result<FocusNodes<S>, ValidationError> {
        let nodes = store.objects_for_shacl_path(focus_node, shape.path())?;

        Ok(FocusNodes::new(nodes))
    }

    fn record_validation(&mut self, node: Object, shape_idx: ShapeLabelIdx, outcome: ValidationOutcome);

    fn has_validated(&self, node: &Object, shape_idx: ShapeLabelIdx) -> bool;

    /// Returns the cached validation outcome for a given `(node, shape_idx)` pair, if any.
    ///
    /// Returns an owned [`ValidationOutcome`] so that implementations backed by concurrent
    /// data structures can return data without tying the lifetime to an internal lock guard.
    fn get_cached_outcome(&self, node: &Object, shape_idx: ShapeLabelIdx) -> Option<ValidationOutcome>;

    /// Which fixpoint semantics to assume when a recursive shape reference
    /// (a cycle) is encountered during validation.
    fn recursion_semantics(&self) -> RecursionSemantics;

    /// Whether `(node, shape_idx)` is currently being validated further up
    /// this engine's own call stack — i.e. a nested reference back to it
    /// would be a cyclic (recursive) shape reference. Unlike
    /// [`Self::has_validated`], this is per-engine, in-progress state, not
    /// the shared, finished-results cache.
    fn is_in_chain(&self, node: &Object, shape_idx: ShapeLabelIdx) -> bool;

    /// Marks `(node, shape_idx)` as currently being validated, so a nested
    /// call that reaches it again can be detected via [`Self::is_in_chain`].
    fn chain_enter(&mut self, node: Object, shape_idx: ShapeLabelIdx);

    /// Un-marks `(node, shape_idx)` once its validation has finished.
    fn chain_exit(&mut self, node: &Object, shape_idx: ShapeLabelIdx);

    /// This engine's own node expression state, never shared across forks.
    fn node_expr_state(&mut self) -> &mut NodeExprState;

    /// The values of the only variable `query` projects, for the SPARQL node expressions.
    fn select_values(&self, _store: &S, _query: &str) -> Result<Vec<S::Term>, NodeExprEvalError> {
        Err(NodeExprEvalError::SparqlUnsupported)
    }

    /// The values of the only variable `query` projects, with the variables of `bindings`
    /// pre-bound to their terms. Pre-binding can bind blank nodes, which a VALUES clause cannot.
    fn select_values_prebound(
        &self,
        _store: &S,
        _query: &str,
        _bindings: &[(&str, &S::Term)],
    ) -> Result<Vec<S::Term>, NodeExprEvalError> {
        Err(NodeExprEvalError::SparqlUnsupported)
    }

    /// What validating a shape keeps.
    fn retention(&self) -> Retention {
        Retention::default()
    }

    /// Sets [`Self::retention`], which an engine that does not keep it ignores.
    fn set_retention(&mut self, _retention: Retention) {}

    /// The tracker told which `(focus node, shape)` pair is being validated, to
    /// tell the valid and invalid subgraphs apart, if any.
    fn subgraph_tracker(&self) -> Option<&SubgraphTracker> {
        None
    }

    /// Sets [`Self::subgraph_tracker`], which an engine that does not keep it ignores.
    fn set_subgraph_tracker(&mut self, _tracker: Option<SubgraphTracker>) {}
}

/// What validating a shape keeps, which the processor sets from `ShaclConfig`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// The most results and evidences that validating one shape may hold, `None` for no limit.
    pub max_results: Option<usize>,
    /// Whether validation keeps evidences, which only a report with evidences reads.
    pub store_evidences: bool,
}

impl Default for Retention {
    /// No limit, with evidences kept.
    fn default() -> Self {
        Self {
            max_results: None,
            store_evidences: true,
        }
    }
}

/// What evaluating node expressions keeps for one validation run.
#[derive(Debug, Default)]
pub struct NodeExprState {
    /// Expressions evaluated for the current focus node.
    pub(crate) steps: usize,
    /// Calls to custom functions that are not finished.
    pub(crate) calls: usize,
    /// The nodes failing each `shnex:nodesMatching` shape, `None` while they are found.
    pub(crate) matching: HashMap<ShapeLabelIdx, Option<HashSet<Object>>>,
    /// Whether each shape whose `sh:deactivated` does not read the focus node is deactivated. The
    /// constraints of a shape that have a `sh:deactivated` also have the position of its annotation.
    pub(crate) deactivated: HashMap<(ShapeLabelIdx, Option<(usize, usize)>), bool>,
    /// The target nodes of each shape by their values for the properties of `sh:uniqueValuesFor`.
    pub(crate) unique_values: HashMap<(Object, Vec<IriS>), NodesByValues>,
}

/// The nodes that have the same values, by the values of each property.
pub(crate) type NodesByValues = HashMap<Vec<Vec<String>>, SharedValues>;

#[derive(Debug)]
pub(crate) struct SharedValues {
    /// One of the nodes.
    pub(crate) node: String,
    /// Whether there are other nodes.
    pub(crate) others: bool,
}

#[cfg(feature = "sparql")]
fn select<S: QueryRDF>(store: &S, query: &str, index: &str) -> Result<HashSet<S::Term>, ValidationError> {
    let mut out = HashSet::new();

    let query = store
        .query_select(query)
        .map_err(ValidationError::select_query_error::<S>)?;

    for sol in query.iter() {
        if let Some(sol) = sol.find_solution(index) {
            out.insert(sol.to_owned());
        }
    }

    Ok(out)
}

/// The values a SELECT query binds to its only projected variable, in solution order.
#[cfg(feature = "sparql")]
fn select_values<S: QueryRDF>(store: &S, query: &str) -> Result<Vec<S::Term>, NodeExprEvalError> {
    let solutions = store
        .query_select(query)
        .map_err(|e| NodeExprEvalError::SparqlQuery(e.to_string()))?;
    only_values(&solutions)
}

/// [`select_values`] with the variables of `bindings` pre-bound to their terms.
#[cfg(feature = "sparql")]
fn select_values_prebound<S: QueryRDF>(
    store: &S,
    query: &str,
    bindings: &[(&str, &S::Term)],
) -> Result<Vec<S::Term>, NodeExprEvalError> {
    let solutions = store
        .query_select_prebound(query, bindings)
        .ok_or(NodeExprEvalError::SparqlPrebindingUnsupported)?
        .map_err(|e| NodeExprEvalError::SparqlQuery(e.to_string()))?;
    only_values(&solutions)
}

/// The values of the only projected variable of `solutions`, in solution order.
#[cfg(feature = "sparql")]
fn only_values<S: QueryRDF>(solutions: &QuerySolutions<S>) -> Result<Vec<S::Term>, NodeExprEvalError> {
    let mut out = Vec::new();
    for solution in solutions.iter() {
        let [var] = solution.variables().as_slice() else {
            return Err(NodeExprEvalError::SparqlProjection(solution.variables().len()));
        };
        // An unbound value is no value
        if let Some(term) = solution.find_solution(var) {
            out.push(term.clone());
        }
    }
    Ok(out)
}

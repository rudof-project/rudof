use crate::error::ValidationError;
use crate::ir::{IRComponent, IRSchema, IRShape, ShapeLabelIdx};
use crate::validator::RecursionSemantics;
use crate::validator::cache::SharedTyping;
use crate::validator::constraints::{NativeValidator, ShaclComponent, ValidatorDeref};
use crate::validator::engine::{Engine, NodeExprState, Retention};
use crate::validator::index::ClassIndex;
use crate::validator::nodes::{FocusNodes, ValueNodes};
use crate::validator::report::ValidationOutcome;
use crate::validator::subgraph::SubgraphTracker;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::{Object, Term, Triple};
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::HashSet;
use std::fmt::Debug;
use std::sync::Arc;

#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;

pub struct NativeEngine {
    /// Shared, thread-safe typing cache.
    cache: SharedTyping,
    /// Pre-built inverted index mapping classes to their instances and subclasses.
    class_index: Option<Arc<ClassIndex>>,
    /// Fixpoint semantics used to cut recursive shape references.
    recursion_semantics: RecursionSemantics,
    /// `(node, shape)` pairs currently being validated further up this
    /// engine's own call stack. Per-engine, in-progress state — never
    /// shared across forks, unlike `cache`.
    chain: HashSet<(Object, ShapeLabelIdx)>,
    node_exprs: NodeExprState,
    retention: Retention,
    /// Shared across forks, as they validate parts of the same run.
    subgraph_tracker: Option<SubgraphTracker>,
}

impl NativeEngine {
    pub fn new(recursion_semantics: RecursionSemantics) -> Self {
        Self {
            cache: SharedTyping::new(),
            class_index: None,
            recursion_semantics,
            chain: HashSet::new(),
            node_exprs: NodeExprState::default(),
            retention: Retention::default(),
            subgraph_tracker: None,
        }
    }

    fn build_indexes_impl<RDF: NeighsRDF + Debug + 'static>(&mut self, store: &RDF) -> Result<(), ValidationError> {
        self.class_index = Some(Arc::new(ClassIndex::build(store)?));
        Ok(())
    }

    fn target_node_impl<RDF: NeighsRDF + Debug + 'static>(
        &self,
        node: &Object,
    ) -> Result<FocusNodes<RDF>, ValidationError> {
        let node: RDF::Term = node.clone().into();
        if node.is_blank_node() {
            Err(ValidationError::TargetNodeBNode)
        } else {
            Ok(FocusNodes::single(node.clone()))
        }
    }

    fn target_class_impl<RDF: NeighsRDF + Debug + 'static>(
        &self,
        store: &RDF,
        class: &Object,
    ) -> Result<FocusNodes<RDF>, ValidationError> {
        if let Some(index) = &self.class_index {
            let focus_nodes = index
                .shacl_instances_of(class)
                .into_iter()
                .map(|obj| -> RDF::Term { obj.clone().into() });
            return Ok(FocusNodes::from_iter(focus_nodes));
        }

        let cls: RDF::Term = class.clone().into();
        let focus_nodes = store
            .shacl_instances_of(&cls)
            .map_err(ValidationError::new_graph_error::<RDF>)?
            .map(|s| RDF::subject_as_term(&s));

        Ok(FocusNodes::from_iter(focus_nodes))
    }

    fn target_subject_of_impl<RDF: NeighsRDF + Debug + 'static>(
        &self,
        store: &RDF,
        predicate: &IriS,
    ) -> Result<FocusNodes<RDF>, ValidationError> {
        let pred: RDF::IRI = predicate.clone().into();
        let subjects = store
            .triples_with_predicate(&pred)
            .map_err(ValidationError::new_graph_error::<RDF>)?
            .map(Triple::into_subject)
            .map(Into::into);
        Ok(FocusNodes::from_iter(subjects))
    }

    fn target_object_of_impl<RDF: NeighsRDF + Debug + 'static>(
        &self,
        store: &RDF,
        predicate: &IriS,
    ) -> Result<FocusNodes<RDF>, ValidationError> {
        let pred: RDF::IRI = predicate.clone().into();
        let objects = store
            .triples_with_predicate(&pred)
            .map_err(ValidationError::new_graph_error::<RDF>)?
            .map(Triple::into_object);
        Ok(FocusNodes::from_iter(objects))
    }

    /// A shape that is also a class targets its SHACL instances, as
    /// `sh:targetClass` does.
    fn implicit_target_class_impl<RDF: NeighsRDF + Debug + 'static>(
        &self,
        store: &RDF,
        shape: &Object,
    ) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_class_impl(store, shape)
    }
}

#[cfg(not(feature = "sparql"))]
impl<RDF: NeighsRDF + Debug + 'static> Engine<RDF> for NativeEngine {
    fn build_indexes(&mut self, store: &RDF) -> Result<(), ValidationError> {
        self.build_indexes_impl(store)
    }

    fn fork(&self) -> Box<dyn Engine<RDF>> {
        Box::new(NativeEngine {
            cache: self.cache.clone(),
            class_index: self.class_index.clone(),
            recursion_semantics: self.recursion_semantics,
            chain: HashSet::new(),
            node_exprs: NodeExprState::default(),
            retention: self.retention,
            subgraph_tracker: self.subgraph_tracker.clone(),
        })
    }

    fn evaluate(
        &mut self,
        store: &RDF,
        shape: &IRShape,
        component: &IRComponent,
        value_nodes: &ValueNodes<RDF>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let shacl_component = ShaclComponent::new(component);
        let validator: &dyn NativeValidator<RDF> = shacl_component.deref();
        validator.validate_native(
            component,
            shape,
            store,
            self,
            value_nodes,
            source_shape,
            maybe_path,
            shapes_graph,
        )
    }

    fn target_node(&self, _: &RDF, node: &Object) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_node_impl(node)
    }

    fn target_class(&self, store: &RDF, class: &Object) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_class_impl(store, class)
    }

    fn target_subject_of(&self, store: &RDF, predicate: &IriS) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_subject_of_impl(store, predicate)
    }

    fn target_object_of(&self, store: &RDF, predicate: &IriS) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_object_of_impl(store, predicate)
    }

    fn implicit_target_class(&self, store: &RDF, shape: &Object) -> Result<FocusNodes<RDF>, ValidationError> {
        self.implicit_target_class_impl(store, shape)
    }

    fn record_validation(&mut self, node: Object, shape_idx: ShapeLabelIdx, outcome: ValidationOutcome) {
        self.cache.record(node, shape_idx, outcome);
    }

    fn has_validated(&self, node: &Object, shape_idx: ShapeLabelIdx) -> bool {
        self.cache.has_validated(node, shape_idx)
    }

    fn get_cached_outcome(&self, node: &Object, shape_idx: ShapeLabelIdx) -> Option<ValidationOutcome> {
        self.cache.get_outcome(node, shape_idx)
    }

    fn recursion_semantics(&self) -> RecursionSemantics {
        self.recursion_semantics
    }

    fn is_in_chain(&self, node: &Object, shape_idx: ShapeLabelIdx) -> bool {
        self.chain.contains(&(node.clone(), shape_idx))
    }

    fn chain_enter(&mut self, node: Object, shape_idx: ShapeLabelIdx) {
        self.chain.insert((node, shape_idx));
    }

    fn chain_exit(&mut self, node: &Object, shape_idx: ShapeLabelIdx) {
        self.chain.remove(&(node.clone(), shape_idx));
    }

    fn node_expr_state(&mut self) -> &mut NodeExprState {
        &mut self.node_exprs
    }

    fn retention(&self) -> Retention {
        self.retention
    }

    fn set_retention(&mut self, retention: Retention) {
        self.retention = retention;
    }

    fn subgraph_tracker(&self) -> Option<&SubgraphTracker> {
        self.subgraph_tracker.as_ref()
    }

    fn set_subgraph_tracker(&mut self, tracker: Option<SubgraphTracker>) {
        self.subgraph_tracker = tracker;
    }
}

#[cfg(feature = "sparql")]
impl<RDF: NeighsRDF + QueryRDF + Debug + 'static> Engine<RDF> for NativeEngine {
    fn select_values(&self, store: &RDF, query: &str) -> Result<Vec<RDF::Term>, crate::error::NodeExprEvalError> {
        super::select_values(store, query)
    }

    fn select_values_prebound(
        &self,
        store: &RDF,
        query: &str,
        bindings: &[(&str, &RDF::Term)],
    ) -> Result<Vec<RDF::Term>, crate::error::NodeExprEvalError> {
        super::select_values_prebound(store, query, bindings)
    }

    fn build_indexes(&mut self, store: &RDF) -> Result<(), ValidationError> {
        self.build_indexes_impl(store)
    }

    fn fork(&self) -> Box<dyn Engine<RDF>> {
        Box::new(NativeEngine {
            cache: self.cache.clone(),
            class_index: self.class_index.clone(),
            recursion_semantics: self.recursion_semantics,
            chain: HashSet::new(),
            node_exprs: NodeExprState::default(),
            retention: self.retention,
            subgraph_tracker: self.subgraph_tracker.clone(),
        })
    }

    fn evaluate(
        &mut self,
        store: &RDF,
        shape: &IRShape,
        component: &IRComponent,
        value_nodes: &ValueNodes<RDF>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let sparql_validator: Option<&dyn BasicSparqlValidator<RDF>> = match component {
            IRComponent::BasicSparql(constraint) => Some(constraint),
            IRComponent::Custom(constraint) => Some(constraint),
            _ => None,
        };
        if let Some(validator) = sparql_validator {
            return validator.validate_sparql(
                component,
                shape,
                store,
                self,
                value_nodes,
                source_shape,
                maybe_path,
                shapes_graph,
            );
        }

        let shacl_component = ShaclComponent::new(component);
        let validator: &dyn NativeValidator<RDF> = shacl_component.deref();
        validator.validate_native(
            component,
            shape,
            store,
            self,
            value_nodes,
            source_shape,
            maybe_path,
            shapes_graph,
        )
    }

    fn target_node(&self, _: &RDF, node: &Object) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_node_impl(node)
    }

    fn target_class(&self, store: &RDF, class: &Object) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_class_impl(store, class)
    }

    fn target_subject_of(&self, store: &RDF, predicate: &IriS) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_subject_of_impl(store, predicate)
    }

    fn target_object_of(&self, store: &RDF, predicate: &IriS) -> Result<FocusNodes<RDF>, ValidationError> {
        self.target_object_of_impl(store, predicate)
    }

    fn implicit_target_class(&self, store: &RDF, shape: &Object) -> Result<FocusNodes<RDF>, ValidationError> {
        self.implicit_target_class_impl(store, shape)
    }

    fn record_validation(&mut self, node: Object, shape_idx: ShapeLabelIdx, outcome: ValidationOutcome) {
        self.cache.record(node, shape_idx, outcome);
    }

    fn has_validated(&self, node: &Object, shape_idx: ShapeLabelIdx) -> bool {
        self.cache.has_validated(node, shape_idx)
    }

    fn get_cached_outcome(&self, node: &Object, shape_idx: ShapeLabelIdx) -> Option<ValidationOutcome> {
        self.cache.get_outcome(node, shape_idx)
    }

    fn recursion_semantics(&self) -> RecursionSemantics {
        self.recursion_semantics
    }

    fn is_in_chain(&self, node: &Object, shape_idx: ShapeLabelIdx) -> bool {
        self.chain.contains(&(node.clone(), shape_idx))
    }

    fn chain_enter(&mut self, node: Object, shape_idx: ShapeLabelIdx) {
        self.chain.insert((node, shape_idx));
    }

    fn chain_exit(&mut self, node: &Object, shape_idx: ShapeLabelIdx) {
        self.chain.remove(&(node.clone(), shape_idx));
    }

    fn node_expr_state(&mut self) -> &mut NodeExprState {
        &mut self.node_exprs
    }

    fn retention(&self) -> Retention {
        self.retention
    }

    fn set_retention(&mut self, retention: Retention) {
        self.retention = retention;
    }

    fn subgraph_tracker(&self) -> Option<&SubgraphTracker> {
        self.subgraph_tracker.as_ref()
    }

    fn set_subgraph_tracker(&mut self, tracker: Option<SubgraphTracker>) {
        self.subgraph_tracker = tracker;
    }
}

impl Default for NativeEngine {
    fn default() -> Self {
        Self::new(RecursionSemantics::default())
    }
}

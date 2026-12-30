use crate::ast::{ASTSchema, ASTShape};
use crate::constraint_components::{ConstraintComponent, register_component};
use crate::error::ASTError;
use crate::ir::dg::{DependencyGraph, PosNeg, ShapeRecursionKind};
use crate::ir::error::IRError;
use crate::ir::node_expr::IRNodeExpr;
use crate::ir::shape::IRShape;
use crate::ir::shape_label_idx::ShapeLabelIdx;
use crate::ir::{IRComponent, IRRules, IRTarget, RecursionSemantics};
use crate::node_functions::{FunctionKind, NodeFunction, register_function};
use crate::rdf::ShaclParser;
use crate::types::{ClassHierarchy, Target};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfVocabulary, RdfsVocab, ShaclVocab, XsdVocab};
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read};
use std::sync::Arc;
use tracing::warn;

/// The functions that some node expressions and queries call.
#[derive(Clone, Debug, Default)]
struct Calls {
    expressions: BTreeSet<IriS>,
    queries: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub struct IRSchema {
    // imports: Vec<IriS>
    // entailments: Vec<IriS>
    labels_idx_map: HashMap<Object, ShapeLabelIdx>,
    shapes: HashMap<ShapeLabelIdx, IRShape>,
    // This map is used to get the label from the index, but it is not used in the IRSchema itself. It is used in the IRShape to get the label of a shape from its index.
    idx_labels_map: HashMap<ShapeLabelIdx, Object>,
    prefixmap: PrefixMap,
    base: Option<IriS>,
    dependency_graph: DependencyGraph,
    shape_label_counter: usize,
    rules: IRRules,
    class_hierarchy: ClassHierarchy,
    node_functions: BTreeMap<IriS, NodeFunction<IRNodeExpr>>,
    constraint_components: Vec<Arc<ConstraintComponent>>,
    /// Whether a node expression or a constraint runs SPARQL queries.
    uses_sparql: bool,
    /// The first SPARQL query with `SERVICE`.
    service_query: Option<String>,
    /// The calls outside of the bodies of the functions, and without the queries of the rules, which
    /// always run in memory.
    calls: Calls,
    /// The calls in the body of each function.
    function_calls: BTreeMap<IriS, Calls>,
    /// The properties that `sh:closed sh:ByTypes` allows for the instances of each class, only if a
    /// shape has it.
    properties_by_type: HashMap<Object, HashSet<IriS>>,
}

impl IRSchema {
    pub fn new(prefixmap: PrefixMap) -> Self {
        Self {
            labels_idx_map: HashMap::new(),
            idx_labels_map: HashMap::new(),
            shapes: HashMap::new(),
            prefixmap,
            base: None,
            dependency_graph: DependencyGraph::new(),
            shape_label_counter: 0,
            rules: IRRules::default(),
            class_hierarchy: ClassHierarchy::default(),
            node_functions: BTreeMap::new(),
            constraint_components: Vec::new(),
            uses_sparql: false,
            service_query: None,
            calls: Calls::default(),
            function_calls: BTreeMap::new(),
            properties_by_type: HashMap::new(),
        }
    }

    pub fn from_reader<R: Read>(
        reader: &mut R,
        source_name: &str,
        format: &RDFFormat,
        base: Option<&str>,
        reader_mode: &ReaderMode,
    ) -> Result<Self, IRError> {
        let mut graph = OxigraphInMemory::new();
        graph.merge_from_reader(reader, source_name, format, base, reader_mode)?;
        let ast = ShaclParser::new(graph).parse()?;

        ast.try_into()
    }

    pub fn from_str(
        data: &str,
        format: &RDFFormat,
        base: Option<&str>,
        reader_mode: &ReaderMode,
    ) -> Result<Self, IRError> {
        Self::from_reader(&mut Cursor::new(data), "String", format, base, reader_mode)
    }

    #[must_use]
    pub fn with_base(mut self, base: Option<IriS>) -> Self {
        self.base = base;
        self
    }

    pub fn prefix_map(&self) -> &PrefixMap {
        &self.prefixmap
    }

    /// The prefix map to show terms in messages: the prefixes of the shapes graph,
    /// plus `xsd:` when the shapes graph doesn't declare it, so that a literal
    /// shows as `"3"^^xsd:integer` and not with the full datatype IRI.
    pub fn prefix_map_for_messages(&self) -> PrefixMap {
        let mut prefixmap = self.prefixmap.clone();
        if prefixmap.find("xsd").is_none() {
            prefixmap.add_prefix("xsd", XsdVocab::base_iri().clone());
        }
        prefixmap
    }

    pub fn base(&self) -> Option<&IriS> {
        self.base.as_ref()
    }

    pub fn get_shape_from_idx(&self, shape_idx: &ShapeLabelIdx) -> Option<&IRShape> {
        self.shapes.get(shape_idx)
    }

    pub fn get_shape_from_idx_e(&self, shape_idx: &ShapeLabelIdx) -> Result<&IRShape, IRError> {
        self.get_shape_from_idx(shape_idx)
            .ok_or(IRError::ShapeNotFound(*shape_idx))
    }

    pub fn get_shape(&self, sref: &Object) -> Option<&IRShape> {
        let idx = self.labels_idx_map.get(sref)?;
        self.shapes.get(idx)
    }

    /// Returns the `ShapeLabelIdx` for the given shape reference `Object`, if it exists.
    /// The SHACL inference rules of the shapes graph.
    pub fn rules(&self) -> &IRRules {
        &self.rules
    }

    pub fn get_idx(&self, sref: &Object) -> Option<&ShapeLabelIdx> {
        self.labels_idx_map.get(sref)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Object, &IRShape)> {
        self.labels_idx_map.iter().map(move |(node, label_idx)| {
            let shape = self.shapes.get(label_idx).unwrap_or_else(|| {
                panic!(
                    "Internal error: Shape label index {label_idx} for node {node} not found in shapes map: {:?}",
                    self.shapes
                )
            });
            (node, shape)
        })
    }

    /// Adds targets to a shape of the schema.
    pub fn add_targets(&mut self, shape: &Object, targets: Vec<IRTarget>) -> Result<(), IRError> {
        let ir_shape = self
            .labels_idx_map
            .get(shape)
            .and_then(|idx| self.shapes.get_mut(idx))
            .ok_or_else(|| ASTError::from(shape.clone()))?;
        ir_shape.add_targets(targets);
        // A target can refer to other shapes
        self.build_dependency_graph();
        Ok(())
    }

    /// Iterate over all shapes that have at least one target.
    pub fn iter_with_targets(&self) -> impl Iterator<Item = (&Object, &IRShape)> {
        self.iter().filter(|(_, shape)| !shape.targets().is_empty())
    }

    /// Classifies every shape by how it participates in recursion (not
    /// recursive, positive recursive, stratified recursive, or
    /// non-stratified recursive). See [`ShapeRecursionKind`].
    ///
    /// A schema that compiled successfully never contains a
    /// non-stratified shape — [`Self::compile_with_recursion`] rejects
    /// those outright — but the classification is still exposed here so
    /// callers (e.g. the `shacl` command) can report each shape's kind.
    pub fn recursion_kinds(&self) -> HashMap<&Object, ShapeRecursionKind> {
        self.dependency_graph
            .shape_recursion_kinds()
            .into_iter()
            .filter_map(|(idx, kind)| self.idx_labels_map.get(&idx).map(|label| (label, kind)))
            .collect()
    }

    /// Returns the indices of shapes with targets, grouped into topological levels.
    ///
    /// Shapes in the same level have no dependency relationship with each other and
    /// can therefore be validated in parallel. Dependencies are placed at lower
    /// levels than the shapes that reference them, so iterating from level 0 upward
    /// ensures that a shape's sub-shapes are validated (and cached) before the
    /// shape itself runs.
    ///
    /// Shapes that do not appear in the dependency graph at all (isolated shapes
    /// with no `sh:node`/`sh:and`/etc. references) are treated as level-0 shapes.
    pub(crate) fn shapes_with_targets_by_level(&self) -> Vec<Vec<ShapeLabelIdx>> {
        let graph_levels = self.dependency_graph.topological_levels();

        // Track which indices appear in the dependency graph
        let in_graph: HashSet<ShapeLabelIdx> = graph_levels.iter().flatten().copied().collect();

        // Shapes not in the graph are fully independent -> level 0
        let mut level0: Vec<ShapeLabelIdx> = self
            .labels_idx_map
            .values()
            .copied()
            .filter(|idx| !in_graph.contains(idx))
            .filter(|idx| self.shapes.get(idx).is_some_and(|s| !s.targets().is_empty()))
            .collect();
        level0.sort_unstable();

        // Add graph level-0 shapes that have targets
        if let Some(graph_l0) = graph_levels.first() {
            level0.extend(
                graph_l0
                    .iter()
                    .copied()
                    .filter(|idx| self.shapes.get(idx).is_some_and(|s| !s.targets().is_empty())),
            );
        }

        let mut result: Vec<Vec<ShapeLabelIdx>> = Vec::new();
        if !level0.is_empty() {
            result.push(level0);
        }

        // Remaining levels (skip index 0, already handled above)
        for graph_level in graph_levels.iter().skip(1) {
            let level_with_targets: Vec<ShapeLabelIdx> = graph_level
                .iter()
                .copied()
                .filter(|idx| self.shapes.get(idx).is_some_and(|s| !s.targets().is_empty()))
                .collect();
            if !level_with_targets.is_empty() {
                result.push(level_with_targets);
            }
        }

        result
    }
}

impl IRSchema {
    fn get_next_idx(&mut self) -> usize {
        let out = self.shape_label_counter;
        self.shape_label_counter += 1;
        out
    }

    pub fn register_shape(
        &mut self,
        id: &Object,
        shape: Option<&ASTShape>,
        ast: &ASTSchema,
    ) -> Result<ShapeLabelIdx, IRError> {
        let shape = match shape {
            None => ast.get_shape(id).ok_or::<ASTError>(id.clone().into())?,
            Some(shape) => shape,
        };

        match self.labels_idx_map.get(id) {
            None => {
                let label_idx = ShapeLabelIdx::new(self.get_next_idx());
                self.labels_idx_map.insert(id.clone(), label_idx);
                self.idx_labels_map.insert(label_idx, id.clone());
                let compiled = crate::with_stack(|| IRShape::compile(shape, ast, self))?;
                self.shapes.insert(label_idx, compiled);
                Ok(label_idx)
            },
            Some(idx) => Ok(*idx),
        }
    }

    pub fn register_shapes(&mut self, ids: Vec<Object>, ast: &ASTSchema) -> Result<Vec<ShapeLabelIdx>, IRError> {
        ids.into_iter().map(|id| self.register_shape(&id, None, ast)).collect()
    }

    /// Compiles with [`RecursionSemantics::default`] — i.e. a shapes graph
    /// with a cyclic shape reference is rejected. Use
    /// [`Self::compile_with_recursion`] to opt into accepting one.
    pub fn compile(ast: &ASTSchema) -> Result<Self, IRError> {
        Self::compile_with_recursion(ast, RecursionSemantics::default())
    }

    /// Compiles a shapes graph, controlling whether a cyclic shape
    /// reference is accepted and, if so, how it's resolved at validation
    /// time. See [`RecursionSemantics`].
    pub fn compile_with_recursion(ast: &ASTSchema, recursion_semantics: RecursionSemantics) -> Result<Self, IRError> {
        let mut schema_ir = Self::new(ast.prefixmap().clone()).with_base(ast.base().cloned());

        schema_ir.class_hierarchy = ast.class_hierarchy().clone();
        schema_ir.constraint_components = ast.constraint_components().to_vec();

        for (id, shape) in ast.iter() {
            schema_ir.register_shape(id, Some(shape), ast)?;
        }
        // Compiling a rule can register the shapes its node expressions refer to
        schema_ir.rules = IRRules::compile(ast, &mut schema_ir);
        for (iri, function) in ast.node_functions() {
            let outside = std::mem::take(&mut schema_ir.calls);
            let function = NodeFunction {
                kind: function.kind,
                parameters: function.parameters.clone(),
                body: IRNodeExpr::compile(&function.body, ast, &mut schema_ir)?,
            };
            schema_ir.node_functions.insert(iri.clone(), function);
            let calls = std::mem::replace(&mut schema_ir.calls, outside);
            schema_ir.function_calls.insert(iri.clone(), calls);
        }

        schema_ir.build_properties_by_type();

        schema_ir.build_dependency_graph();

        if schema_ir.dependency_graph.has_cycles() {
            warn!(
                "The dependency graph has cycles. This is known as a recursive schema and the SHACL semantics for these schemas is implementation dependent"
            );

            // A cycle is safe to accept (subject to `recursion_semantics`)
            // as long as it's not `NonStratified`: either it's built purely
            // from monotonic constraints, or every negating constraint it
            // carries targets a shape that doesn't itself depend on any
            // recursion — see `ShapeRecursionKind` for the full condition.
            let is_stratified = schema_ir.dependency_graph.is_stratified();

            if !is_stratified || !recursion_semantics.allows_recursion() {
                let cycles: Vec<Vec<Object>> = schema_ir
                    .dependency_graph
                    .cycles()
                    .into_iter()
                    .map(|cycle| {
                        cycle
                            .into_iter()
                            .map(|idx| {
                                schema_ir.idx_labels_map.get(&idx).cloned().unwrap_or_else(|| {
                                    panic!(
                                        "Internal error: Shape label index {idx} not found in idx_labels_map: {:?}",
                                        schema_ir.idx_labels_map
                                    )
                                })
                            })
                            .collect()
                    })
                    .collect();
                let shown = show_cycles(&cycles, &schema_ir.prefixmap);
                if !is_stratified {
                    warn!(
                        "Warning: The dependency graph has non-stratified negation: a negating constraint reaches back into a recursive shape. This may lead to unexpected behavior in SHACL validation"
                    );
                    return Err(IRError::DependencyGraphHasNegativeCycles { cycles, shown });
                }
                warn!(
                    "Recursive shapes are disabled (recursion_semantics = none): rejecting the cyclic schema. Set recursion_semantics to \"lfp\" or \"gfp\" to allow it."
                );
                return Err(IRError::DependencyGraphHasCycles { cycles, shown });
            }
            warn!(
                "The cycle is stratified (any negation in it targets recursion-free shapes): validation will handle it via the configured recursion semantics."
            );
        }

        Ok(schema_ir)
    }

    /// A custom node expression function of the shapes graph.
    pub fn node_function(&self, iri: &IriS) -> Option<&NodeFunction<IRNodeExpr>> {
        self.node_functions.get(iri)
    }

    #[cfg(feature = "sparql")]
    pub(crate) fn node_functions(&self) -> impl Iterator<Item = (&IriS, &NodeFunction<IRNodeExpr>)> {
        self.node_functions.iter()
    }

    /// The custom constraint components of the shapes graph.
    pub fn constraint_components(&self) -> &[Arc<ConstraintComponent>] {
        &self.constraint_components
    }

    /// Whether the evaluation of the schema runs SPARQL queries, so that the data needs a SPARQL store.
    pub fn uses_sparql(&self) -> bool {
        self.uses_sparql
    }

    pub(crate) fn set_uses_sparql(&mut self) {
        self.uses_sparql = true;
    }

    /// Fails if a SPARQL query of the schema has `SERVICE` and `allow_service` is false. Call this
    /// function before the rules or the validation run a query.
    pub fn check_service(&self, allow_service: bool) -> Result<(), IRError> {
        match &self.service_query {
            Some(query) if !allow_service => Err(IRError::ServiceNotAllowed(query.clone())),
            _ => Ok(()),
        }
    }

    /// A function of the shapes graph that a query of the validation calls.
    #[cfg(feature = "sparql")]
    pub(crate) fn function_called_in_query(&self) -> Option<&IriS> {
        let mut visited = BTreeSet::new();
        let mut pending = vec![&self.calls];
        while let Some(calls) = pending.pop() {
            let mut declared = self.node_functions.iter().filter(|(_, f)| f.kind == FunctionKind::List);
            if let Some((iri, _)) = declared.find(|(iri, _)| calls.queries.contains(iri.as_str())) {
                return Some(iri);
            }
            let called = calls.expressions.iter().filter(|iri| visited.insert(*iri));
            pending.extend(called.filter_map(|iri| self.function_calls.get(iri)));
        }
        None
    }

    pub(crate) fn record_function_call(&mut self, function: &IriS) {
        self.calls.expressions.insert(function.clone());
    }

    /// Records what the validation has to know of `query`, which has its prefixes.
    pub(crate) fn record_query(&mut self, query: &str) {
        self.record_service(query);
        #[cfg(feature = "sparql")]
        self.calls.queries.extend(rudof_rdf::rdf_impl::called_functions(
            &query.replace("$PATH", "<urn:x-rudof:path>"),
        ));
    }

    /// Records `query`, with its prefixes, if it has `SERVICE`.
    pub(crate) fn record_service(&mut self, query: &str) {
        #[cfg(feature = "sparql")]
        if self.service_query.is_none() && crate::ir::prebinding::has_service(query) {
            self.service_query = Some(query.to_owned());
        }
        // Without the feature, no query runs
        #[cfg(not(feature = "sparql"))]
        let _ = query;
    }

    /// The properties that `sh:closed sh:ByTypes` allows for the instances of `class`.
    pub(crate) fn properties_by_type(&self, class: &Object) -> impl Iterator<Item = &IriS> {
        self.properties_by_type.get(class).into_iter().flatten()
    }

    fn build_properties_by_type(&mut self) {
        let is_by_types = |c: &IRComponent| matches!(c, IRComponent::Closed(closed) if closed.by_types());
        if !self
            .shapes
            .values()
            .any(|shape| shape.components().iter().any(is_by_types))
        {
            return;
        }
        let mut class_shapes: HashMap<&Object, Vec<&Object>> = HashMap::new();
        for (id, shape) in self.iter() {
            for target in shape.targets() {
                if let Target::Class(class) = target {
                    class_shapes.entry(class).or_default().push(id);
                }
            }
        }
        let nodes = self.labels_idx_map.keys().chain(self.class_hierarchy.classes());
        self.properties_by_type = nodes
            .map(|node| (node.clone(), self.collect_properties(node, &class_shapes)))
            .collect();
    }

    /// The function `collectProperties` of
    /// <https://www.w3.org/TR/shacl12-core/#ClosedConstraintComponent>.
    fn collect_properties(&self, node: &Object, class_shapes: &HashMap<&Object, Vec<&Object>>) -> HashSet<IriS> {
        let mut properties = HashSet::new();
        let mut visited = HashSet::new();
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            if !visited.insert(node) {
                continue;
            }
            if self.class_hierarchy.is_class(node) {
                pending.extend(self.class_hierarchy.superclasses(node));
                pending.extend(class_shapes.get(node).into_iter().flatten().copied());
            }
            let Some(shape) = self.get_shape(node) else {
                continue;
            };
            for idx in shape.property_shapes() {
                if let Some(IRShape::PropertyShape(property)) = self.get_shape_from_idx(idx) {
                    properties.extend(property.path().pred().cloned());
                }
            }
            if let IRShape::NodeShape(shape) = shape {
                pending.extend(shape.components().iter().filter_map(|component| match component {
                    IRComponent::Node(node) => self.idx_labels_map.get(node.shape()),
                    _ => None,
                }));
            }
        }
        properties
    }

    pub(crate) fn build_dependency_graph(&mut self) {
        let mut dg = DependencyGraph::new();
        let mut cache = HashSet::new();

        // `self.shapes` is a `HashMap`, whose iteration order is randomized per process.
        // The order in which shapes enter the graph is the order cycles are listed in,
        // so we iterate over a deterministic, sorted order of shape indices to make the
        // resulting dependency graph reproducible across runs.
        let mut indices: Vec<ShapeLabelIdx> = self.shapes.keys().copied().collect();
        indices.sort_unstable();

        for idx in indices {
            let shape = self.shapes.get(&idx).expect("index collected from self.shapes.keys()");
            shape.add_edges(idx, &mut dg, PosNeg::Pos, self, &mut cache);
        }

        self.dependency_graph = dg;
    }
}

/// Shows each cycle as a list of shapes with prefixed names: `[:S, _:b0], [:T, :U]`
fn show_cycles(cycles: &[Vec<Object>], prefixmap: &PrefixMap) -> String {
    cycles
        .iter()
        .map(|cycle| {
            let shapes: Vec<String> = cycle.iter().map(|shape| shape.show_qualified(prefixmap)).collect();
            format!("[{}]", shapes.join(", "))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl TryFrom<ASTSchema> for IRSchema {
    type Error = IRError;

    fn try_from(value: ASTSchema) -> Result<Self, Self::Error> {
        IRSchema::compile(&value)
    }
}

impl TryFrom<&ASTSchema> for IRSchema {
    type Error = IRError;

    fn try_from(value: &ASTSchema) -> Result<Self, Self::Error> {
        IRSchema::compile(value)
    }
}

impl IRSchema {
    // TODO - Maybe change error type to IRerror
    pub fn build_graph<RDF: BuildRDF>(&self) -> Result<RDF, IRError> {
        let mut graph = RDF::empty();

        graph.set_prefix_map(self.prefixmap.clone());
        graph.add_prefix("rdf", RdfVocab::base_iri());
        graph.add_prefix("xsd", XsdVocab::base_iri());
        graph.add_prefix("sh", ShaclVocab::base_iri());
        if self.class_hierarchy != ClassHierarchy::default() || !self.node_functions.is_empty() {
            graph.add_prefix("rdfs", RdfsVocab::base_iri());
        }

        graph.add_base(&self.base().cloned());

        self.labels_idx_map.iter().try_for_each(|(_, idx)| {
            let shape = self.shapes.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;

            // rudof_rdf writes a SHACL path without a check, in about 410 KiB at the depth limit in a debug build
            crate::with_stack(|| shape.register(&mut graph, &self.shapes))
        })?;

        for (iri, function) in &self.node_functions {
            crate::with_stack(|| register_function(iri, function, &mut graph, &self.shapes))?;
        }

        for component in &self.constraint_components {
            register_component(component, &mut graph)?;
        }

        for class in self.class_hierarchy.classes() {
            let class: RDF::Subject = class.clone().try_into().unwrap_or_else(|_| unreachable!());
            graph
                .add_type(class, RdfsVocab::rdfs_class())
                .map_err(|e| IRError::from_rdf_err::<RDF>("add type", e))?;
        }
        for (class, superclass) in self.class_hierarchy.subclass_pairs() {
            let class: RDF::Subject = class.clone().try_into().unwrap_or_else(|_| unreachable!());
            graph
                .add_triple(
                    class,
                    RdfsVocab::rdfs_subclass_of_str(),
                    RDF::object_as_term(superclass),
                )
                .map_err(IRError::add_triple::<RDF>)?;
        }

        Ok(graph)
    }
}

impl Display for IRSchema {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "SHACL shapes graph IR")?;

        for (node, shape) in self.shapes.iter() {
            writeln!(f, "[{node}] -> {shape}")?;
        }
        writeln!(f, "Dependency graph: {}", self.dependency_graph)?;

        let mut recursive_shapes: Vec<(&Object, ShapeRecursionKind)> = self
            .recursion_kinds()
            .into_iter()
            .filter(|(_, kind)| *kind != ShapeRecursionKind::NonRecursive)
            .collect();
        if recursive_shapes.is_empty() {
            writeln!(f, "Recursive shapes: none")
        } else {
            recursive_shapes.sort_by_key(|(label, _)| label.to_string());
            writeln!(f, "Recursive shapes:")?;
            for (label, kind) in recursive_shapes {
                writeln!(f, "  {label}: {kind}")?;
            }
            Ok(())
        }
    }
}

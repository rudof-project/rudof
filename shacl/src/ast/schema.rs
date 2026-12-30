use crate::ast::node_expr::ASTNodeExpr;
use crate::ast::rule::ASTRules;
use crate::ast::shape::ASTShape;
use crate::constraint_components::ConstraintComponent;
use crate::node_functions::NodeFunction;
use crate::types::ClassHierarchy;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use std::collections::hash_map::IntoIter;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Display, Formatter};
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct ASTSchema {
    // imports: Vec<IriS>
    // entailments: Vec<IriS>
    shapes: HashMap<Object, ASTShape>,
    prefixmap: PrefixMap,
    base: Option<IriS>,
    rules: ASTRules,
    class_hierarchy: ClassHierarchy,
    node_functions: BTreeMap<IriS, NodeFunction<ASTNodeExpr>>,
    constraint_components: Vec<Arc<ConstraintComponent>>,
}

impl ASTSchema {
    pub fn new() -> Self {
        ASTSchema {
            shapes: HashMap::new(),
            prefixmap: PrefixMap::new(),
            base: None,
            rules: ASTRules::default(),
            class_hierarchy: ClassHierarchy::default(),
            node_functions: BTreeMap::new(),
            constraint_components: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    #[must_use]
    pub fn with_prefixmap(mut self, prefixmap: PrefixMap) -> Self {
        self.prefixmap = prefixmap;
        self
    }

    #[must_use]
    pub fn with_shapes(mut self, shapes: HashMap<Object, ASTShape>) -> Self {
        self.shapes = shapes;
        self
    }

    #[must_use]
    pub fn with_rules(mut self, rules: ASTRules) -> Self {
        self.rules = rules;
        self
    }

    #[must_use]
    pub fn with_class_hierarchy(mut self, class_hierarchy: ClassHierarchy) -> Self {
        self.class_hierarchy = class_hierarchy;
        self
    }

    #[must_use]
    pub fn with_node_functions(mut self, node_functions: BTreeMap<IriS, NodeFunction<ASTNodeExpr>>) -> Self {
        self.node_functions = node_functions;
        self
    }

    /// The custom node expression functions of the shapes graph.
    pub fn node_functions(&self) -> &BTreeMap<IriS, NodeFunction<ASTNodeExpr>> {
        &self.node_functions
    }

    #[must_use]
    pub fn with_constraint_components(mut self, components: Vec<Arc<ConstraintComponent>>) -> Self {
        self.constraint_components = components;
        self
    }

    /// The custom constraint components of the shapes graph.
    pub fn constraint_components(&self) -> &[Arc<ConstraintComponent>] {
        &self.constraint_components
    }

    /// The classes of the shapes graph. It is empty if no shape depends on them.
    pub fn class_hierarchy(&self) -> &ClassHierarchy {
        &self.class_hierarchy
    }

    /// The SHACL inference rules of the shapes graph.
    pub fn rules(&self) -> &ASTRules {
        &self.rules
    }

    pub fn prefixmap(&self) -> &PrefixMap {
        &self.prefixmap
    }

    pub fn base(&self) -> Option<&IriS> {
        self.base.as_ref()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Object, &ASTShape)> {
        // `self.shapes` is a `HashMap`, whose iteration order is randomized per process.
        // Shape registration order feeds into dependency-graph construction (see
        // `IRSchema::compile`), so we sort by a canonical string form here to make that
        // order reproducible across runs.
        let mut entries: Vec<(&Object, &ASTShape)> = self.shapes.iter().collect();
        entries.sort_by_key(|(a, _)| a.to_string());
        entries.into_iter()
    }

    pub fn get_shape(&self, sref: &Object) -> Option<&ASTShape> {
        self.shapes.get(sref)
    }
}

impl IntoIterator for ASTSchema {
    type Item = (Object, ASTShape);
    type IntoIter = IntoIter<Object, ASTShape>;

    fn into_iter(self) -> Self::IntoIter {
        self.shapes.into_iter()
    }
}

impl Display for ASTSchema {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        for (id, shape) in self.shapes.iter() {
            writeln!(f, "{id} -> {shape}")?;
        }
        Ok(())
    }
}

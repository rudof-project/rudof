use crate::ast::{ASTSchema, ASTShape};
use crate::ir::dg::{DependencyGraph, PosNeg};
use crate::ir::error::IRError;
use crate::ir::{IRSchema, IRShape, ShapeLabelIdx};
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

/// The [conditions](https://www.w3.org/TR/shacl12-core/#condition) of a shape. The shape applies only
/// to the focus nodes that conform to all of them.
#[derive(Debug, Clone, Default)]
pub struct Conditions {
    /// The values of `sh:condition`.
    declared: Vec<ShapeLabelIdx>,
    /// The superclasses of the declared conditions that are classes and node shapes.
    inherited: Vec<ShapeLabelIdx>,
}

impl Conditions {
    pub(crate) fn compile(conditions: &[Object], ast: &ASTSchema, ir: &mut IRSchema) -> Result<Self, IRError> {
        let hierarchy = ast.class_hierarchy();
        let is_class_shape =
            |node: &Object| hierarchy.is_class(node) && matches!(ast.get_shape(node), Some(ASTShape::NodeShape(_)));
        let mut visited: HashSet<&Object> = conditions.iter().collect();
        let mut pending: Vec<&Object> = conditions.iter().filter(|c| is_class_shape(c)).collect();
        let mut inherited = Vec::new();
        while let Some(class) = pending.pop() {
            for superclass in hierarchy.superclasses(class) {
                if visited.insert(superclass) {
                    pending.push(superclass);
                    if is_class_shape(superclass) {
                        inherited.push(superclass.clone());
                    }
                }
            }
        }
        Ok(Conditions {
            declared: ir.register_shapes(conditions.to_vec(), ast)?,
            inherited: ir.register_shapes(inherited, ast)?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.declared.is_empty()
    }

    /// The values of `sh:condition`.
    pub fn declared(&self) -> &[ShapeLabelIdx] {
        &self.declared
    }

    /// All the shapes that a focus node must conform to.
    pub fn iter(&self) -> impl Iterator<Item = &ShapeLabelIdx> {
        self.declared.iter().chain(&self.inherited)
    }

    pub(crate) fn register<RDF: BuildRDF>(
        &self,
        id: &Object,
        graph: &mut RDF,
        shapes_map: &HashMap<ShapeLabelIdx, IRShape>,
    ) -> Result<(), IRError> {
        for idx in &self.declared {
            let condition = shapes_map.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;
            let id: RDF::Subject = id.clone().try_into().unwrap_or_else(|_| unreachable!());
            graph
                .add_triple(id, ShaclVocab::sh_condition(), condition.id().clone())
                .map_err(IRError::add_triple::<RDF>)?;
        }
        Ok(())
    }

    pub(crate) fn add_edges(
        &self,
        idx: ShapeLabelIdx,
        dg: &mut DependencyGraph,
        posneg: PosNeg,
        ir: &IRSchema,
        cache: &mut HashSet<ShapeLabelIdx>,
    ) {
        for condition in self.iter() {
            if let Some(shape) = ir.get_shape_from_idx(condition) {
                // A node that conforms to the condition can fail the shape, as in sh:not
                dg.add_edge(idx, *condition, PosNeg::Neg);
                if cache.insert(*condition) {
                    shape.add_edges(*condition, dg, posneg, ir, cache);
                }
            }
        }
    }
}

impl Display for Conditions {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let conditions: Vec<_> = self.iter().map(ToString::to_string).collect();
        write!(f, "[{}]", conditions.join(", "))
    }
}

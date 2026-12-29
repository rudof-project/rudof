use serde::{Deserialize, Serialize};

use super::{
    dependency_graph::{DependencyGraph, PosNeg},
    node_constraint::NodeConstraint,
    shape::{Shape, cond_reifier_shapes},
    shape_expr_info::ShapeExprInfo,
    triple_term::TripleTermExpr,
};
use crate::{Expr, Pred, ShapeLabelIdx, ir::schema_ir::SchemaIR};
use std::{
    collections::{HashMap, HashSet},
    fmt::Display,
    vec,
};

#[derive(Debug, PartialEq, Clone, Default, Serialize, Deserialize)]
pub enum ShapeExpr {
    ShapeOr {
        exprs: Vec<ShapeLabelIdx>,
    },
    ShapeAnd {
        exprs: Vec<ShapeLabelIdx>,
    },
    ShapeNot {
        expr: ShapeLabelIdx,
    },
    NodeConstraint(Box<NodeConstraint>),
    Shape(Box<Shape>),
    TripleTerm(Box<TripleTermExpr>),
    External {},
    Ref {
        idx: ShapeLabelIdx,
    },

    #[default]
    Empty,
}

impl ShapeExpr {
    pub fn mk_ref(idx: ShapeLabelIdx) -> ShapeExpr {
        ShapeExpr::Ref { idx }
    }

    pub fn direct_references(&self) -> Vec<ShapeLabelIdx> {
        match self {
            ShapeExpr::ShapeOr { exprs, .. } | ShapeExpr::ShapeAnd { exprs, .. } => exprs.to_vec(),
            ShapeExpr::ShapeNot { expr, .. } => vec![*expr],
            // The parts of a triple term are other terms
            ShapeExpr::NodeConstraint(_)
            | ShapeExpr::External {}
            | ShapeExpr::Empty
            | ShapeExpr::Shape(_)
            | ShapeExpr::TripleTerm(_) => vec![],
            ShapeExpr::Ref { idx } => vec![*idx],
        }
    }

    pub fn get_triple_exprs(&self, schema: &SchemaIR) -> Vec<Expr> {
        match self {
            // Should be an error? extending from OR
            ShapeExpr::ShapeAnd { exprs, .. } => exprs
                .iter()
                .flat_map(|e| {
                    let info = schema.find_shape_idx(e).unwrap();
                    info.expr().get_triple_exprs(schema)
                })
                .collect(),
            ShapeExpr::ShapeOr { .. } | ShapeExpr::ShapeNot { .. } => Vec::new(), /*schema
            .find_shape_idx(expr)
            .map(|info| info.expr().get_triple_exprs(schema))
            .unwrap_or_default() */
            ShapeExpr::NodeConstraint(_nc) => vec![],
            ShapeExpr::Shape(s) => vec![s.triple_expr().clone()],
            ShapeExpr::TripleTerm(_) | ShapeExpr::External {} | ShapeExpr::Empty => vec![],
            ShapeExpr::Ref { idx } => {
                let info = schema.find_shape_idx(idx).unwrap();
                info.expr().get_triple_exprs(schema)
            },
        }
    }

    /// Get the references in this shape expression.
    pub fn references(&self, schema: &SchemaIR) -> HashMap<Pred, Vec<ShapeLabelIdx>> {
        let mut visited = HashSet::new();
        self.references_visited(schema, &mut visited)
    }

    pub(crate) fn references_visited(
        &self,
        schema: &SchemaIR,
        visited: &mut HashSet<ShapeLabelIdx>,
    ) -> HashMap<Pred, Vec<ShapeLabelIdx>> {
        match self {
            ShapeExpr::ShapeOr { exprs, .. } => exprs.iter().fold(HashMap::new(), |mut acc, expr| {
                let refs = if visited.insert(*expr) {
                    schema
                        .find_shape_idx(expr)
                        .map(|info| info.expr().references_visited(schema, visited))
                        .unwrap_or_default()
                } else {
                    HashMap::new()
                };
                for (p, v) in refs {
                    acc.entry(p).or_default().extend(v);
                }
                acc
            }),
            ShapeExpr::ShapeAnd { exprs, .. } => exprs.iter().fold(HashMap::new(), |mut acc, expr| {
                let refs = if visited.insert(*expr) {
                    schema
                        .find_shape_idx(expr)
                        .map(|info| info.expr().references_visited(schema, visited))
                        .unwrap_or_default()
                } else {
                    HashMap::new()
                };
                for (p, v) in refs {
                    acc.entry(p).or_default().extend(v);
                }
                acc
            }),
            ShapeExpr::ShapeNot { expr, .. } => {
                if visited.insert(*expr) {
                    schema
                        .find_shape_idx(expr)
                        .map(|info| info.expr().references_visited(schema, visited))
                        .unwrap_or_default()
                } else {
                    HashMap::new()
                }
            },
            ShapeExpr::NodeConstraint(_nc) => HashMap::new(),
            ShapeExpr::Shape(s) => s.references_visited(schema, visited),
            ShapeExpr::Ref { idx } => {
                let mut map = HashMap::new();
                map.insert(Pred::default(), vec![*idx]);
                // Also collect the references of the referenced shape expression, so that
                // value-reference dependencies behind `<B> @<A>` indirections (eg the
                // branches of an extended ShapeOr) are scheduled for typing.
                if visited.insert(*idx)
                    && let Some(info) = schema.find_shape_idx(idx)
                {
                    for (p, v) in info.expr().references_visited(schema, visited) {
                        map.entry(p).or_default().extend(v);
                    }
                }
                map
            },
            ShapeExpr::TripleTerm(_) | ShapeExpr::External {} | ShapeExpr::Empty => HashMap::new(),
        }
    }

    /// Calls `f` with this shape expression and with each one that is about the same node: its
    /// operands, the shapes that it refers to and the ones that it extends.
    pub fn for_each_on_node<'a>(&'a self, schema: &'a SchemaIR, f: &mut dyn FnMut(&'a ShapeExpr)) {
        let mut visited = HashSet::new();
        let mut pending = vec![self];
        while let Some(se) = pending.pop() {
            f(se);
            let next = match se {
                ShapeExpr::Shape(shape) => shape.extends().clone(),
                _ => se.direct_references(),
            };
            pending.extend(
                next.into_iter()
                    .filter(|idx| visited.insert(*idx))
                    .filter_map(|idx| schema.find_shape_idx(&idx))
                    .map(ShapeExprInfo::expr),
            );
        }
    }

    /// The shapes of the reifier blocks of the triple constraints on the node, by the predicate of
    /// the triple constraint.
    pub fn reifier_references(&self, schema: &SchemaIR) -> HashMap<Pred, Vec<ShapeLabelIdx>> {
        let mut result: HashMap<Pred, Vec<ShapeLabelIdx>> = HashMap::new();
        self.for_each_on_node(schema, &mut |se| {
            if let ShapeExpr::Shape(shape) = se {
                for (_, pred, cond) in shape.triple_expr().components() {
                    let shapes = cond_reifier_shapes(&cond);
                    if !shapes.is_empty() {
                        result.entry(pred).or_default().extend(shapes);
                    }
                }
            }
        });
        result
    }

    /// The constraints on the node that ask for a triple term.
    pub fn triple_terms<'a>(&'a self, schema: &'a SchemaIR) -> Vec<&'a TripleTermExpr> {
        let mut result = Vec::new();
        self.for_each_on_node(schema, &mut |se| {
            if let ShapeExpr::TripleTerm(tt) = se {
                result.push(&**tt);
            }
        });
        result
    }

    /// Get the predicates used in this shape expression.
    /// For ShapeOr, ShapeAnd and ShapeNot, it will recursively get the predicates from
    /// the referenced shapes.
    /// For Shape, it will get the predicates from the shape.
    /// For NodeConstraint and External, it will return an empty set.
    /// For Ref, it will get the predicates from the referenced shape.
    /// For Empty, it will return an empty set.
    /// This will used the direct predicates of the shape, not the ones from extends.
    /// To get the predicates including extends, use the method preds_extends of `SchemaIR`
    pub fn preds(&self, schema: &SchemaIR) -> HashSet<Pred> {
        let mut visited = HashSet::new();
        self.preds_visited(schema, &mut visited)
    }

    /// `visited` holds the shapes already visited, so that a shape that refers
    /// to itself (e.g. `:A @:A AND { :p . }`) is visited only once
    fn preds_visited(&self, schema: &SchemaIR, visited: &mut HashSet<ShapeLabelIdx>) -> HashSet<Pred> {
        let mut preds = HashSet::new();
        let mut visit = |idx: &ShapeLabelIdx, preds: &mut HashSet<Pred>| {
            if visited.insert(*idx) {
                let info = schema.find_shape_idx(idx).unwrap();
                preds.extend(info.expr().preds_visited(schema, visited));
            }
        };
        match self {
            ShapeExpr::ShapeOr { exprs, .. } | ShapeExpr::ShapeAnd { exprs, .. } => {
                for e in exprs {
                    visit(e, &mut preds);
                }
            },
            ShapeExpr::ShapeNot { expr, .. } => visit(expr, &mut preds),
            ShapeExpr::NodeConstraint(_nc) => {},
            ShapeExpr::Shape(s) => {
                preds.extend(s.preds());
            },
            ShapeExpr::Ref { idx } => visit(idx, &mut preds),
            ShapeExpr::TripleTerm(_) | ShapeExpr::External {} | ShapeExpr::Empty => {},
        }
        preds
    }

    /// Adds PosNeg edges to the dependency graph.
    pub(crate) fn add_edges<'a>(
        &'a self,
        source: ShapeLabelIdx,
        graph: &mut DependencyGraph,
        pos_neg: PosNeg,
        schema: &'a SchemaIR,
        visited: &mut Vec<&'a ShapeExpr>,
    ) {
        match self {
            ShapeExpr::ShapeOr { exprs, .. } | ShapeExpr::ShapeAnd { exprs, .. } => {
                for expr in exprs {
                    if let Some(info) = schema.find_shape_idx(expr) {
                        let expr = info.expr();
                        if visited.contains(&expr) {
                            continue;
                        }
                        visited.push(expr);
                        expr.add_edges(source, graph, pos_neg, schema, visited);
                    }
                }
            },
            ShapeExpr::ShapeNot { expr, .. } => {
                if let Some(info) = schema.find_shape_idx(expr) {
                    let expr = info.expr();
                    if visited.contains(&expr) {
                    } else {
                        visited.push(expr);
                        expr.add_edges(source, graph, pos_neg.change(), schema, visited);
                    }
                }
            },
            ShapeExpr::Shape(s) => s.add_edges(source, graph, pos_neg),
            ShapeExpr::Ref { idx } => {
                graph.add_edge(source, *idx, pos_neg);
            },
            ShapeExpr::TripleTerm(tt) => {
                for idx in tt.references() {
                    graph.add_edge(source, idx, pos_neg);
                }
            },
            ShapeExpr::NodeConstraint(_) | ShapeExpr::External {} | ShapeExpr::Empty => {},
        }
    }

    // TODO: Improve the visualization of shape expressions
    /*pub fn show_qualified(&self, prefixmap: &prefixmap::PrefixMap) -> String {
        match self {
            ShapeExpr::ShapeOr { exprs, .. } => format!(
                "({})",
                exprs
                    .iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join(" OR ")
            ),
            ShapeExpr::ShapeAnd { exprs, .. } => format!(
                "({})",
                exprs
                    .iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join(" AND ")
            ),
            ShapeExpr::ShapeNot { expr, .. } => format!("(NOT {})", expr.to_string()),
            ShapeExpr::NodeConstraint(nc) => nc.to_string(),
            ShapeExpr::Shape(shape) => shape.show_qualified(prefixmap),
            ShapeExpr::External {} => "External".to_string(),
            ShapeExpr::Ref { idx } => format!("@{}", idx),
            ShapeExpr::Empty => "{}".to_string(),
        }
    }*/
}

impl Display for ShapeExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShapeExpr::ShapeOr { exprs, .. } => write!(
                f,
                "OR({})",
                exprs.iter().map(|e| format!("{e}")).collect::<Vec<_>>().join(", ")
            ),
            ShapeExpr::ShapeAnd { exprs, .. } => write!(
                f,
                "AND({})",
                exprs.iter().map(|e| format!("{e}")).collect::<Vec<_>>().join(", ")
            ),
            ShapeExpr::ShapeNot { expr, .. } => write!(f, "NOT {expr}"),
            ShapeExpr::NodeConstraint(nc) => write!(f, "{nc}"),
            ShapeExpr::Shape(shape) => write!(f, "{shape}"),
            ShapeExpr::TripleTerm(tt) => write!(f, "{tt}"),
            ShapeExpr::External {} => write!(f, "External"),
            ShapeExpr::Ref { idx } => write!(f, "@{idx}"),
            ShapeExpr::Empty => write!(f, "<Empty>"),
        }
    }
}

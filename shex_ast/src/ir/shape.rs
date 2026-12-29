use super::{
    annotation::Annotation,
    dependency_graph::{DependencyGraph, PosNeg},
    reifier_block::ReifierBlock,
    sem_act::SemAct,
};
use crate::ast::cond_kind::CondKind;
use crate::{Expr, Pred, ShapeLabelIdx, ir::schema_ir::SchemaIR};
use itertools::Itertools;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fmt::Display,
};

#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct Shape {
    closed: bool,
    closed_non_asserted: bool,
    extra: Vec<Pred>,
    expr: Expr,
    sem_acts: Vec<SemAct>,
    annotations: Vec<Annotation>,
    preds: Vec<Pred>,
    extends: Vec<ShapeLabelIdx>,
    // references: HashMap<Pred, Vec<ShapeLabelIdx>>,
}

impl Shape {
    pub fn new(
        closed: bool,
        extra: Vec<Pred>,
        expr: Expr,
        sem_acts: Vec<SemAct>,
        annotations: Vec<Annotation>,
        preds: Vec<Pred>,
        extends: Vec<ShapeLabelIdx>,
        // references: HashMap<Pred, Vec<ShapeLabelIdx>>,
    ) -> Self {
        Shape {
            closed,
            closed_non_asserted: false,
            extra,
            expr,
            sem_acts,
            annotations,
            preds,
            extends,
        }
    }

    /// `CLOSED NONASSERTED`, or the part of `CLOSED ALL` about the non-asserted triples
    #[must_use]
    pub fn with_closed_non_asserted(mut self, closed_non_asserted: bool) -> Self {
        self.closed_non_asserted = closed_non_asserted;
        self
    }

    pub fn extends(&self) -> &Vec<ShapeLabelIdx> {
        &self.extends
    }

    pub fn preds(&self) -> Vec<Pred> {
        self.preds.clone()
    }

    pub fn extra(&self) -> &Vec<Pred> {
        &self.extra
    }

    /// Whether `EXTRA` permits the triples of `pred` that match no triple constraint. The assertion
    /// mark must be the same. `EXTRA NONASSERTED` permits the triples of both directions, and
    /// `EXTRA` only the outgoing ones.
    pub fn is_extra(&self, pred: &Pred) -> bool {
        (pred.is_direct() || pred.is_non_asserted())
            && self
                .extra
                .iter()
                .any(|e| e.iri() == pred.iri() && e.is_non_asserted() == pred.is_non_asserted())
    }

    /// Get the references in this shape expression.
    pub fn references(&self, schema: &SchemaIR) -> HashMap<Pred, Vec<ShapeLabelIdx>> {
        let mut visited = HashSet::new();
        self.references_visited(schema, &mut visited)
    }

    /// Like [`Self::references`] but threads a `visited` set through the traversal so
    /// that cycles through `extends` (or through references reached from them) terminate
    /// instead of recursing forever.
    pub(crate) fn references_visited(
        &self,
        schema: &SchemaIR,
        visited: &mut HashSet<ShapeLabelIdx>,
    ) -> HashMap<Pred, Vec<ShapeLabelIdx>> {
        let mut result = self.get_value_expr_references();
        for e in &self.extends {
            if visited.insert(*e)
                && let Some(info) = schema.find_shape_idx(e)
            {
                let refs = info.expr().references_visited(schema, visited);
                for (p, v) in refs {
                    result.entry(p).or_default().extend(v);
                }
            }
        }
        result
    }

    /// Regular Bag expression that corresponds to the triple expression of the shape
    /// Replace by expr which easier to remember?
    pub fn triple_expr(&self) -> &Expr {
        &self.expr
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn is_closed_non_asserted(&self) -> bool {
        self.closed_non_asserted
    }

    /*pub fn show_qualified(&self) -> String {
        let closed = if self.closed { "CLOSED" } else { "" };
        let extra = if self.extra.is_empty() {
            "".to_string()
        } else {
            format!("EXTRA [{}]", self.extra.iter().join(" "))
        };
        format!("Shape {closed}{extra}")
    }*/

    /// Adds an edge to each shape referenced by a triple constraint, also when
    /// the reference is inside an `And` (e.g. `:p @:S %ext{ ... %}`).
    ///
    /// `EXTRA` adds no negative edge, although a value of an extra predicate
    /// that doesn't match the reference is allowed: with it, common recursive
    /// schemas like `:C [ :a ] OR EXTRA :p { :p @:C + }` would be rejected as
    /// non-stratified. So the negative structure test `Cycle2Extra` of the test
    /// suite (`:S EXTRA :a { :a @:S }`) is not rejected.
    ///
    /// The constructs of RDF 1.2 have no such schemas in use, so they follow the
    /// specification: below `EXTRA`, a reference in a reifier block and the value
    /// of a `NONASSERTED` triple constraint are negated.
    ///
    /// A shape also refers to the shapes that it extends, and they refer to it: a
    /// node conforms to a shape if it conforms to one of its extensions.
    pub fn add_edges(&self, source: ShapeLabelIdx, graph: &mut DependencyGraph, pos_neg: PosNeg) {
        for (_component, pred, cond) in self.expr.components() {
            let is_extra = if pred.is_wildcard() {
                self.extra.iter().any(Pred::is_non_asserted)
            } else {
                self.is_extra(&pred)
            };
            let below_extra = if is_extra { PosNeg::neg() } else { pos_neg };
            let mut refs = Vec::new();
            collect_cond_refs(&cond, &mut refs);
            for r in refs {
                graph.add_edge(source, r, if pred.is_non_asserted() { below_extra } else { pos_neg });
            }
            for r in cond_reifier_shapes(&cond) {
                graph.add_edge(source, r, below_extra);
            }
        }
        for e in &self.extends {
            graph.add_edge(source, *e, PosNeg::pos());
            graph.add_edge(*e, source, PosNeg::pos());
        }
    }

    fn get_value_expr_references(&self) -> HashMap<Pred, Vec<ShapeLabelIdx>> {
        let mut result: HashMap<Pred, Vec<ShapeLabelIdx>> = HashMap::new();
        for (_component, pred, cond) in self.expr.components() {
            let mut refs = Vec::new();
            collect_cond_refs(&cond, &mut refs);
            if !refs.is_empty() {
                result.entry(pred.clone()).or_default().extend(refs);
            }
        }
        result
    }
}

/// Collects the shape references in a condition, including those nested in an
/// `And` (e.g. a triple constraint `<p> @<S> %<ext>{ ... %}` compiles its value
/// expression and semantic actions to `And([semAct, Ref(S)])`).
fn collect_cond_refs<C>(cond: &C, refs: &mut Vec<ShapeLabelIdx>)
where
    C: std::borrow::Borrow<crate::Cond>,
{
    match cond.borrow() {
        rbe::MatchCond::Single(_single_cond) => {},
        rbe::MatchCond::And(match_conds) => {
            for c in match_conds {
                collect_cond_refs(c, refs);
            }
        },
        rbe::MatchCond::Ref(r) => refs.push(*r),
    }
}

/// The shapes of the reifier blocks in a condition.
pub fn cond_reifier_shapes(cond: &crate::Cond) -> Vec<ShapeLabelIdx> {
    cond_reifier_blocks(cond)
        .into_iter()
        .flatten()
        .filter_map(ReifierBlock::shape)
        .collect()
}

/// The reifier blocks in a condition, if the triple constraint has them.
pub fn cond_reifier_blocks(cond: &crate::Cond) -> Option<&[ReifierBlock]> {
    match cond {
        rbe::MatchCond::Single(single) => match single.kind() {
            Some(CondKind::Reifiers(blocks)) => Some(blocks),
            _ => None,
        },
        rbe::MatchCond::And(conds) => conds.iter().find_map(cond_reifier_blocks),
        rbe::MatchCond::Ref(_) => None,
    }
}

impl Display for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let extends = if self.extends.is_empty() {
            "".to_owned()
        } else {
            format!("EXTENDS [{}]", self.extends.iter().map(ToString::to_string).join(" "))
        };
        let closed = match (self.closed, self.closed_non_asserted) {
            (true, true) => "CLOSED ALL",
            (true, false) => "CLOSED",
            (false, true) => "CLOSED NONASSERTED",
            (false, false) => "",
        };
        let extra = if self.extra.is_empty() {
            "".to_owned()
        } else {
            format!("EXTRA [{}]", self.extra.iter().join(" "))
        };
        let preds = if self.preds.is_empty() {
            "".to_owned()
        } else {
            self.preds.iter().join(",")
        };
        write!(f, "Shape {extends}{closed}{extra} ")?;
        write!(f, "Preds: {preds}")?;
        write!(f, ", TripleExpr: {}", self.expr)?;
        /*write!(
            f,
            ", References: [{}]",
            self.references()
                .iter()
                .map(|(p, ls)| format!("{}->{}", p, ls.iter().join(" ")))
                .join(", ")
        )?;*/
        Ok(())
    }
}

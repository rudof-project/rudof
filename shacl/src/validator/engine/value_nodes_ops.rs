use crate::error::ValidationError;
use crate::ir::{IRNodeExpr, IRNodeShape, IRPropertyShape, IRSchema, IRShape};
use crate::node_functions::Scope;
use crate::validator::engine::Engine;
use crate::validator::nodes::{FocusNodes, ValueNodes};
use rudof_rdf::rdf_core::{NeighsRDF, Rdf};
use std::fmt::Debug;

pub(crate) trait ValueNodesOps<RDF: Rdf> {
    fn value_nodes(
        &self,
        store: &RDF,
        focus_nodes: &FocusNodes<RDF>,
        runner: &mut dyn Engine<RDF>,
        shapes_graph: &IRSchema,
    ) -> Result<ValueNodes<RDF>, ValidationError>;
}

impl<RDF: NeighsRDF + Debug> ValueNodesOps<RDF> for IRShape {
    fn value_nodes(
        &self,
        store: &RDF,
        focus_nodes: &FocusNodes<RDF>,
        runner: &mut dyn Engine<RDF>,
        shapes_graph: &IRSchema,
    ) -> Result<ValueNodes<RDF>, ValidationError> {
        match self {
            IRShape::NodeShape(ns) => ns.value_nodes(store, focus_nodes, runner, shapes_graph),
            IRShape::PropertyShape(ps) => ps.value_nodes(store, focus_nodes, runner, shapes_graph),
        }
    }
}

impl<RDF: NeighsRDF + Debug> ValueNodesOps<RDF> for IRNodeShape {
    fn value_nodes(
        &self,
        _: &RDF,
        focus_nodes: &FocusNodes<RDF>,
        _: &mut dyn Engine<RDF>,
        _: &IRSchema,
    ) -> Result<ValueNodes<RDF>, ValidationError> {
        let value_nodes = focus_nodes.iter().map(|n| (n.clone(), FocusNodes::single(n.clone())));
        Ok(ValueNodes::from_iter(value_nodes))
    }
}

impl<RDF: NeighsRDF + Debug> ValueNodesOps<RDF> for IRPropertyShape {
    fn value_nodes(
        &self,
        store: &RDF,
        focus_nodes: &FocusNodes<RDF>,
        runner: &mut dyn Engine<RDF>,
        shapes_graph: &IRSchema,
    ) -> Result<ValueNodes<RDF>, ValidationError> {
        focus_nodes
            .iter()
            .map(|n| {
                let mut values = runner.path(store, self, n)?;
                if let Some(expr) = self.values() {
                    let computed = evaluate(expr, store, n, runner, shapes_graph)?;
                    values = FocusNodes::from_iter(values.iter().cloned().chain(computed));
                }
                if values.is_empty()
                    && let Some(expr) = self.default_value()
                {
                    values = FocusNodes::from_iter(evaluate(expr, store, n, runner, shapes_graph)?);
                }
                Ok((n.clone(), values))
            })
            .collect()
    }
}

/// Evaluates `expr` for `focus` with an empty scope and a step count of its own.
fn evaluate<RDF: NeighsRDF + Debug>(
    expr: &IRNodeExpr,
    store: &RDF,
    focus: &RDF::Term,
    runner: &mut dyn Engine<RDF>,
    shapes_graph: &IRSchema,
) -> Result<Vec<RDF::Term>, ValidationError> {
    // The shape may be validated inside the evaluation of an outer expression, whose step
    // count is put back afterwards
    let outer_steps = runner.node_expr_state().steps;
    runner.node_expr_state().steps = 0;
    let out = expr.evaluate(store, focus, &Scope::new(), runner, shapes_graph);
    runner.node_expr_state().steps = outer_steps;
    Ok(out?)
}

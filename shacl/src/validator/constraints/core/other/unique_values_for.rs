use crate::error::ValidationError;
use crate::ir::components::UniqueValuesFor;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::validator::constraints::{Validator, violation};
use crate::validator::engine::focus_nodes_ops::FocusNodesOps;
use crate::validator::engine::{Engine, NodesByValues, SharedValues};
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome};
use itertools::Itertools;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug> Validator<S> for UniqueValuesFor {
    fn validate(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        engine: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let key = (shape.id().clone(), self.properties().to_vec());
        if !engine.node_expr_state().unique_values.contains_key(&key) {
            // The focus node does not matter: these are always the target nodes of the shape
            let steps = engine.node_expr_state().steps;
            let targets = shape.focus_nodes(store, engine, shapes_graph)?;
            engine.node_expr_state().steps = steps;

            let mut nodes = NodesByValues::new();
            for node in targets.iter() {
                if let Some(values) = values_of(store, node, self.properties())? {
                    let node = node.to_string();
                    nodes
                        .entry(values)
                        .and_modify(|shared| shared.others |= shared.node != node)
                        .or_insert(SharedValues { node, others: false });
                }
            }
            engine.node_expr_state().unique_values.insert(key.clone(), nodes);
        }
        let targets = &engine.node_expr_state().unique_values[&key];

        let mut outcome = ValidationOutcome::new();
        for (fnode, nodes) in value_nodes.iter() {
            let focus = S::term_as_object(fnode)?;
            for node in nodes.iter() {
                let values = values_of(store, node, self.properties())?;
                let shared = values.and_then(|values| targets.get(&values));
                if shared.is_some_and(|shared| shared.others || shared.node != node.to_string()) {
                    let msg = format!(
                        "Another target node has the same values as {node} for {}",
                        self.properties().iter().join(", ")
                    );
                    outcome.push_violation(violation(component, shape, focus.clone(), maybe_path, &msg));
                } else {
                    outcome.push_evidence(
                        Evidence::new(focus.clone(), Object::iri(component.into()))
                            .with_source(Some(shape.id().clone()))
                            .with_path(maybe_path.cloned()),
                    );
                }
            }
        }
        Ok(outcome)
    }
}

/// The values of each property, in a fixed order, or `None` if no property has values.
fn values_of<S: NeighsRDF>(
    store: &S,
    node: &S::Term,
    properties: &[IriS],
) -> Result<Option<Vec<Vec<String>>>, ValidationError> {
    if S::term_as_subject(node).is_err() {
        return Ok(None);
    }
    let mut all = Vec::with_capacity(properties.len());
    for property in properties {
        let values = store.objects_for(node, &property.clone().into())?;
        all.push(values.iter().map(ToString::to_string).sorted().collect::<Vec<_>>());
    }
    Ok(all.iter().any(|values| !values.is_empty()).then_some(all))
}

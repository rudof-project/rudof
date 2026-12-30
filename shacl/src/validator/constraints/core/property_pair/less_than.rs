use crate::error::ValidationError;
use crate::ir::components::LessThan;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::types::MessageMap;
#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
use crate::validator::constraints::NativeValidator;
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome, ValidationResult};
#[cfg(feature = "sparql")]
use indoc::formatdoc;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug + 'static> NativeValidator<S> for LessThan {
    fn validate_native(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let mut outcome = ValidationOutcome::new();
        let component = Object::Iri(component.into());

        for (fnode, nodes) in value_nodes.iter() {
            let fnode_obj = S::term_as_object(fnode)?;

            match store.objects_for_shacl_path(fnode, self.path()) {
                Ok(others) => {
                    // Collect nodes to compare
                    for other in others {
                        let node1 = S::term_as_object(&other)?;
                        for value in nodes.iter() {
                            let node2 = S::term_as_object(value)?;
                            let msg = match node2.partial_cmp(&node1) {
                                None => Some(format!(
                                    "LessThan constraint violated: {node1} is not comparable to {node2}"
                                )),
                                Some(ord) if ord.is_ge() => Some(format!(
                                    "LessThan constraint violated: {node1} is not less than {node2}"
                                )),
                                _ => None,
                            };

                            let node_obj = S::term_as_object(value).ok();
                            if let Some(msg) = msg {
                                let vr = ValidationResult::new(
                                    fnode_obj.clone(),
                                    component.clone(),
                                    shape.severity().clone(),
                                )
                                .with_message(MessageMap::from(msg))
                                .with_path(maybe_path.cloned())
                                .with_source(Some(shape.id().clone()))
                                .with_value(node_obj);
                                outcome.push_violation(vr);
                            } else {
                                let ev = Evidence::new(fnode_obj.clone(), component.clone())
                                    .with_path(maybe_path.cloned())
                                    .with_source(Some(shape.id().clone()))
                                    .with_value(node_obj);
                                outcome.push_evidence(ev);
                            }
                        }
                    }
                },
                Err(e) => {
                    let msg = format!(
                        "LessThan: Error trying to find the values of {} from {fnode}: {e}",
                        self.path()
                    );
                    let vr = ValidationResult::new(fnode_obj, component.clone(), shape.severity().clone())
                        .with_path(maybe_path.cloned())
                        .with_message(MessageMap::from(msg))
                        .with_source(Some(shape.id().clone()));
                    outcome.push_violation(vr);
                },
            }
        }

        Ok(outcome)
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for LessThan {
    fn validate_sparql(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        engine: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        // The queries are only for a predicate
        let Some(iri) = self.path().pred() else {
            return self.validate_native(
                component,
                shape,
                store,
                engine,
                value_nodes,
                source_shape,
                maybe_path,
                shapes_graph,
            );
        };
        let component_obj = Object::iri(component.into());
        let mut outcome = ValidationOutcome::new();

        for (fnode, nodes) in value_nodes.iter() {
            let fnode_obj = S::term_as_object(fnode)?;

            // emit one violation per (value_node, comparator) pair where
            // value_node is not strictly less than the comparator. COALESCE(?, false)
            // treats incomparable terms (e.g. cross-datatype) as violations.
            for vn in nodes.iter() {
                let query = formatdoc! {"
                    SELECT ?other WHERE {{
                        {} <{}> ?other .
                        BIND (COALESCE({} < ?other, false) AS ?lt)
                        FILTER (!?lt)
                    }}
                ", fnode, iri, vn};

                let solutions = store
                    .query_select(&query)
                    .map_err(ValidationError::select_query_error::<S>)?;

                let value = S::term_as_object(vn).ok();
                let mut any_violation = false;
                for _ in solutions.iter() {
                    any_violation = true;
                    let msg = format!(
                        "LessThan constraint violated for property {iri}: value is not strictly less than every comparator"
                    );
                    let vr = ValidationResult::new(fnode_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value.clone())
                        .with_message(MessageMap::from(msg));
                    outcome.push_violation(vr);
                }
                if !any_violation {
                    let ev = Evidence::new(fnode_obj.clone(), component_obj.clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_evidence(ev);
                }
            }
        }

        Ok(outcome)
    }
}

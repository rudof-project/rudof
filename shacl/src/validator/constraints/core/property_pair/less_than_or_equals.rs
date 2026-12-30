use crate::error::ValidationError;
use crate::ir::components::LessThanOrEquals;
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

impl<S: NeighsRDF + Debug + 'static> NativeValidator<S> for LessThanOrEquals {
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
        let component = Object::iri(component.into());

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
                                    "LessThanOrEquals constraint violated: {node1} is not comparable to {node2}"
                                )),
                                Some(ord) if ord.is_gt() => Some(format!(
                                    "LessThanOrEquals constraint violated: {node1} is not less or equals than {node2}"
                                )),
                                _ => None,
                            };

                            let node_obj = S::term_as_object(value).ok();
                            if let Some(msg) = msg {
                                let validation_result = ValidationResult::new(
                                    fnode_obj.clone(),
                                    component.clone(),
                                    shape.severity().clone(),
                                )
                                .with_message(MessageMap::from(msg))
                                .with_path(maybe_path.cloned())
                                .with_value(node_obj)
                                .with_source(Some(shape.id().clone()));
                                outcome.push_violation(validation_result);
                            } else {
                                let ev = Evidence::new(fnode_obj.clone(), component.clone())
                                    .with_path(maybe_path.cloned())
                                    .with_value(node_obj)
                                    .with_source(Some(shape.id().clone()));
                                outcome.push_evidence(ev);
                            }
                        }
                    }
                },
                Err(e) => {
                    let msg = format!(
                        "LessThanOrEquals: Error trying to find the values of {} from {fnode}: {e}",
                        self.path()
                    );
                    let validation_result =
                        ValidationResult::new(fnode_obj, component.clone(), shape.severity().clone())
                            .with_message(MessageMap::from(msg))
                            .with_path(maybe_path.cloned())
                            .with_source(Some(shape.id().clone()));
                    outcome.push_violation(validation_result);
                },
            }
        }
        Ok(outcome)
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for LessThanOrEquals {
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

            for vn in nodes.iter() {
                let query = formatdoc! {"
                    SELECT ?other WHERE {{
                        {} <{}> ?other .
                        BIND (COALESCE({} <= ?other, false) AS ?lte)
                        FILTER (!?lte)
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
                        "LessThanOrEquals constraint violated for property {iri}: value is not less than or equal to every comparator"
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

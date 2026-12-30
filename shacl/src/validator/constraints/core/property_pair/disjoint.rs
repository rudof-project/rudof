use crate::error::ValidationError;
use crate::ir::components::Disjoint;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
use crate::validator::constraints::{NativeValidator, validate_with_focus};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
#[cfg(feature = "sparql")]
use crate::validator::report::Evidence;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use crate::validator::report::ValidationResult;
#[cfg(feature = "sparql")]
use indoc::formatdoc;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<S: NeighsRDF + Debug + 'static> NativeValidator<S> for Disjoint {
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
        let check_fn = |f: &S::Term, vn: &S::Term| {
            let Ok(values_to_compare) = store.objects_for_shacl_path(f, self.path()) else {
                return true;
            };

            for value in values_to_compare {
                let value1 = S::term_as_object(vn).unwrap();
                let value2 = S::term_as_object(&value).unwrap();

                if value1 == value2 {
                    return true;
                }
            }
            false
        };

        validate_with_focus(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            check_fn,
            &format!("Disjoint failed. Property {}", self.path()),
            maybe_path,
        )
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for Disjoint {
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
                    ASK {{ {} <{}> {} }}
                ", fnode, iri, vn};

                let ask = store.query_ask(&query).map_err(ValidationError::ask_query_error::<S>)?;
                let value = S::term_as_object(vn).ok();

                if ask {
                    let vr = ValidationResult::new(fnode_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_violation(vr);
                } else {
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

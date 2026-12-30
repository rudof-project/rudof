use crate::error::ValidationError;
use crate::ir::components::Equals;
use crate::ir::{IRComponent, IRSchema, IRShape};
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
use std::collections::HashSet;
use std::fmt::Debug;

impl<S: NeighsRDF + Debug + 'static> NativeValidator<S> for Equals {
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
        let component_obj = Object::iri(component.into());
        let mut outcome = ValidationOutcome::new();

        for (fnode, nodes) in value_nodes.iter() {
            if self.path().pred().is_some() && S::term_as_subject(fnode).is_err() {
                continue;
            }

            let prop_values = store.objects_for_shacl_path(fnode, self.path())?;

            let nodes_set = nodes.iter().collect::<HashSet<_>>();

            let fnode_obj = S::term_as_object(fnode)?;
            let mut any_violation = false;

            for pv in &prop_values {
                if !nodes_set.contains(pv) {
                    any_violation = true;
                    let value = S::term_as_object(pv).ok();
                    let vr = ValidationResult::new(fnode_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_violation(vr);
                }
            }

            for vn in nodes.iter() {
                if !prop_values.contains(vn) {
                    any_violation = true;
                    let value = S::term_as_object(vn).ok();
                    let vr = ValidationResult::new(fnode_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_violation(vr);
                }
            }

            if !any_violation {
                let ev = Evidence::new(fnode_obj, component_obj.clone()).with_path(maybe_path.cloned());
                outcome.push_evidence(ev);
            }
        }

        Ok(outcome)
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for Equals {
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
            let query = formatdoc! {"
                SELECT ?o WHERE {{ {} <{}> ?o }}
            ", fnode, iri};

            let solutions = store
                .query_select(&query)
                .map_err(ValidationError::select_query_error::<S>)?;

            let prop_values: HashSet<S::Term> = solutions
                .iter()
                .filter_map(|sol| sol.find_solution("o").cloned())
                .collect();

            let nodes_set = nodes.iter().collect::<HashSet<_>>();
            let fnode_obj = S::term_as_object(fnode)?;
            let mut any_violation = false;

            for pv in &prop_values {
                if !nodes_set.contains(pv) {
                    any_violation = true;
                    let value = S::term_as_object(pv).ok();
                    let vr = ValidationResult::new(fnode_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_violation(vr);
                }
            }

            for vn in nodes.iter() {
                if !prop_values.contains(vn) {
                    any_violation = true;
                    let value = S::term_as_object(vn).ok();
                    let vr = ValidationResult::new(fnode_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_violation(vr);
                }
            }

            if !any_violation {
                let ev = Evidence::new(fnode_obj, component_obj.clone()).with_path(maybe_path.cloned());
                outcome.push_evidence(ev);
            }
        }

        Ok(outcome)
    }
}

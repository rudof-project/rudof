use crate::constraint_components::CustomConstraint;
#[cfg(feature = "sparql")]
use crate::constraint_components::{SelectedValidator, SparqlValidator};
use crate::error::ValidationError;
#[cfg(feature = "sparql")]
use crate::ir::components::with_prefixes;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::types::{MessageMap, object_to_message_value};
#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
use crate::validator::constraints::NativeValidator;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::path_to_sparql;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::prebound::{ask_prebound, select_prebound};
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::select::validate_select;
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use crate::validator::report::{Evidence, ValidationResult};
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<RDF: NeighsRDF + Debug + 'static> NativeValidator<RDF> for CustomConstraint {
    fn validate_native(
        &self,
        _: &IRComponent,
        _: &IRShape,
        _: &RDF,
        _: &mut dyn Engine<RDF>,
        _: &ValueNodes<RDF>,
        _: Option<&IRShape>,
        _: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        // As for sh:sparql, the validators need a SPARQL engine
        Ok(ValidationOutcome::new())
    }
}

#[cfg(feature = "sparql")]
impl<RDF: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<RDF> for CustomConstraint {
    fn validate_sparql(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &RDF,
        _: &mut dyn Engine<RDF>,
        value_nodes: &ValueNodes<RDF>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let arguments: Vec<(&str, RDF::Term)> = self
            .arguments
            .iter()
            .map(|(parameter, value)| (parameter.name.as_str(), RDF::object_as_term(value)))
            .collect();
        match self.component.validator(maybe_path.is_some()) {
            None => Ok(ValidationOutcome::new()),
            Some(SelectedValidator::Select(validator)) => {
                let path = maybe_path.map(path_to_sparql).unwrap_or_default();
                let query = with_prefixes(&validator.query.replace("$PATH", &path), validator.prefixes.as_ref());
                validate_select(
                    component,
                    shape,
                    shape.severity(),
                    value_nodes,
                    maybe_path,
                    |focus_node| {
                        let mut bindings = references(&arguments);
                        bindings.push(("this", focus_node));
                        select_prebound(store, &query, &bindings)
                    },
                    |variable| self.message(validator, shape, variable),
                )
            },
            Some(SelectedValidator::Ask(validator)) => {
                let query = with_prefixes(&validator.query, validator.prefixes.as_ref());
                let mut outcome = ValidationOutcome::new();
                for (focus_node, values) in value_nodes.iter() {
                    let focus = RDF::term_as_object(focus_node)?;
                    for value in values.iter() {
                        let value_object = RDF::term_as_object(value)?;
                        let mut bindings = references(&arguments);
                        bindings.extend([("this", focus_node), ("value", value)]);
                        let conforms = ask_prebound(store, &query, &bindings)
                            .map_err(|e| ValidationError::QueryError(format!("ASK query failed: {e}")))?;
                        if conforms {
                            outcome.push_evidence(
                                Evidence::new(focus.clone(), Object::Iri(component.into()))
                                    .with_source(Some(shape.id().clone()))
                                    .with_path(maybe_path.cloned())
                                    .with_value(Some(value_object)),
                            );
                            continue;
                        }
                        let message = self.message(validator, shape, |name| match name {
                            "this" => Some(object_to_message_value(&focus)),
                            "value" => Some(object_to_message_value(&value_object)),
                            _ => None,
                        });
                        outcome.push_violation(
                            ValidationResult::new(
                                focus.clone(),
                                Object::Iri(component.into()),
                                shape.severity().clone(),
                            )
                            .with_source(Some(shape.id().clone()))
                            .with_path(maybe_path.cloned())
                            .with_value(Some(value_object))
                            .with_message(message),
                        );
                    }
                }
                Ok(outcome)
            },
        }
    }
}

#[cfg(feature = "sparql")]
impl CustomConstraint {
    /// The message of the validator, of the component or of the shape, with the values of the
    /// variables and of the parameters.
    fn message(
        &self,
        validator: &SparqlValidator,
        shape: &IRShape,
        variable: impl Fn(&str) -> Option<String>,
    ) -> MessageMap {
        let argument = |name: &str| {
            let argument = self.arguments.iter().find(|(parameter, _)| parameter.name == name);
            argument.map(|(_, value)| object_to_message_value(value))
        };
        let declared = validator.message.as_ref().or(self.component.message.as_ref());
        match declared.or(shape.message()) {
            Some(message) => message.interpolate(|name| variable(name).or_else(|| argument(name))),
            None => MessageMap::from(format!("The value does not conform to {}", self.component.iri)),
        }
    }
}

#[cfg(feature = "sparql")]
fn references<'a, T>(bindings: &'a [(&'a str, T)]) -> Vec<(&'a str, &'a T)> {
    bindings.iter().map(|(name, term)| (*name, term)).collect()
}

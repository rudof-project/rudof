use crate::constraint_components::CustomConstraint;
#[cfg(feature = "sparql")]
use crate::constraint_components::{SelectedValidator, SparqlValidator};
use crate::error::ValidationError;
#[cfg(feature = "sparql")]
use crate::ir::components::with_prefixes;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::types::{MessageMap, object_to_message_value};
use crate::validator::constraints::NativeValidator;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::select::validate_select;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::{inject_values_into_where, path_to_sparql};
#[cfg(feature = "sparql")]
use crate::validator::constraints::{BasicSparqlValidator, term_as_sparql};
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use crate::validator::report::{Evidence, ValidationResult};
#[cfg(feature = "sparql")]
use prefixmap::PrefixMap;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::{QueryRDF, QuerySolutions};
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
        let bindings = |variables: &[(&'static str, &RDF::Term)]| -> Vec<(&str, RDF::Term)> {
            let variables = variables.iter().map(|(name, term)| (*name, (*term).clone()));
            variables.chain(arguments.iter().cloned()).collect()
        };

        match self.component.validator(maybe_path.is_some()) {
            None => Ok(ValidationOutcome::new()),
            Some(SelectedValidator::Select(validator)) => {
                let path = maybe_path.map(path_to_sparql).unwrap_or_default();
                let query = validator.query.replace("$PATH", &path);
                validate_select(
                    component,
                    shape,
                    value_nodes,
                    maybe_path,
                    |focus_node| {
                        let bindings = bindings(&[("this", focus_node)]);
                        select(store, &query, validator.prefixes.as_ref(), &bindings)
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
                        if ask(store, &query, &bindings(&[("this", focus_node), ("value", value)]))? {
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
fn select<RDF: QueryRDF>(
    store: &RDF,
    query: &str,
    prefixes: Option<&PrefixMap>,
    bindings: &[(&str, RDF::Term)],
) -> Result<QuerySolutions<RDF>, ValidationError> {
    let prebound = store.query_select_prebound(&with_prefixes(query, prefixes), &references(bindings));
    let solutions = if let Some(solutions) = prebound {
        solutions
    } else {
        let query = inject_values_into_where(query, &values_clause::<RDF>(bindings)?);
        store.query_select(&with_prefixes(&query, prefixes))
    };
    solutions.map_err(ValidationError::select_query_error::<RDF>)
}

#[cfg(feature = "sparql")]
fn ask<RDF: QueryRDF>(store: &RDF, query: &str, bindings: &[(&str, RDF::Term)]) -> Result<bool, ValidationError> {
    let answer = if let Some(answer) = store.query_ask_prebound(query, &references(bindings)) {
        answer
    } else {
        // WHERE is optional in an ASK query
        let values = values_clause::<RDF>(bindings)?;
        store.query_ask(&query.replacen('{', &format!("{{ {values}"), 1))
    };
    answer.map_err(ValidationError::ask_query_error::<RDF>)
}

#[cfg(feature = "sparql")]
fn references<'a, T>(bindings: &'a [(&'a str, T)]) -> Vec<(&'a str, &'a T)> {
    bindings.iter().map(|(name, term)| (*name, term)).collect()
}

/// The bindings for a store that cannot pre-bind variables, such as an endpoint. SPARQL has no
/// syntax for a given blank node.
#[cfg(feature = "sparql")]
fn values_clause<RDF: QueryRDF>(bindings: &[(&str, RDF::Term)]) -> Result<String, ValidationError> {
    let mut names = String::new();
    let mut terms = String::new();
    for (name, term) in bindings {
        let term = term_as_sparql::<RDF>(term).ok_or_else(|| {
            ValidationError::QueryError(format!(
                "cannot pre-bind ${name} to {term}: the data store cannot pre-bind variables"
            ))
        })?;
        names.push_str(&format!("?{name} "));
        terms.push_str(&format!("{term} "));
    }
    Ok(format!("VALUES ( {names}) {{ ( {terms}) }} "))
}

#[cfg(test)]
#[cfg(feature = "sparql")]
mod tests {
    use super::*;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

    /// The queries for a store that cannot pre-bind variables, on a store that can run them.
    #[test]
    fn a_values_clause_binds_the_variables_of_an_endpoint() {
        let data = "<http://example.org/n> <http://example.org/p> \"a\\\"b\"@en .";
        let mut store = OxigraphInMemory::from_str(data, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        store.ensure_store().unwrap();
        let term = |iri: &str| oxrdf::Term::from(oxrdf::NamedNode::new_unchecked(iri));
        let literal = oxrdf::Literal::new_language_tagged_literal_unchecked("a\"b", "en");
        let bindings = [("this", term("http://example.org/n")), ("lang", literal.into())];
        let values = values_clause::<OxigraphInMemory>(&bindings).unwrap();
        let ask = "ASK { $this ?p $lang }".replacen('{', &format!("{{ {values}"), 1);
        assert!(store.query_ask(&ask).unwrap(), "{ask}");
        let select = inject_values_into_where("SELECT $this WHERE { $this ?p $lang }", &values);
        assert_eq!(store.query_select(&select).unwrap().iter().count(), 1, "{select}");

        let blank_node = [("this", oxrdf::BlankNode::default().into())];
        assert!(values_clause::<OxigraphInMemory>(&blank_node).is_err());
    }
}

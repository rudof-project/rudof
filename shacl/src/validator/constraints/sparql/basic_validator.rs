use crate::error::ValidationError;
use crate::ir::components::BasicSparql;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::types::{MessageMap, object_to_message_value};
#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
use crate::validator::constraints::NativeValidator;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::{inject_values_into_where, path_to_sparql};
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
#[cfg(feature = "sparql")]
use crate::validator::report::Evidence;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use crate::validator::report::ValidationResult;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::{QueryRDF, QuerySolutions};
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Object;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Term;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<RDF: NeighsRDF + Debug + 'static> NativeValidator<RDF> for BasicSparql {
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
        // Silently skip since sh:sparql requires a SPARQL engine
        Ok(ValidationOutcome::new())
    }
}

#[cfg(feature = "sparql")]
impl<RDF: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<RDF> for BasicSparql {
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
        if self.deactivated() == Some(true) {
            return Ok(ValidationOutcome::new());
        }

        let prefix_header = self
            .prefixes()
            .map(|p| {
                p.iter()
                    .map(|(prefix, iri)| format!("PREFIX {prefix}: <{iri}>\n"))
                    .collect::<String>()
            })
            .unwrap_or_default();

        // Substitute $PATH placeholder if this is a property shape
        let path_str = maybe_path.map(path_to_sparql).unwrap_or_default();
        let select_with_path = self.select().replace("$PATH", &path_str);

        let constraint_component = Object::Iri(component.into());
        let mut outcome = ValidationOutcome::new();

        for (focus_node, _) in value_nodes.iter() {
            let solutions = select_for_focus(store, &prefix_header, &select_with_path, focus_node)?
                .map_err(ValidationError::select_query_error::<RDF>)?;

            let mut any_violation = false;
            for sol in solutions.iter() {
                // A binding of ?failure = true signals a constraint failure
                if let Some(failure_term) = sol.find_solution("failure")
                    && let Ok(Object::Literal(ConcreteLiteral::BooleanLiteral(true))) =
                        RDF::term_as_object(failure_term)
                {
                    return Err(ValidationError::QueryError(
                        "SPARQL constraint produced a failure".to_owned(),
                    ));
                }

                // Each non-failure solution is a violation
                let result_focus = if let Some(this_term) = sol.find_solution("this") {
                    RDF::term_as_object(this_term)?
                } else {
                    RDF::term_as_object(focus_node)?
                };

                // sh:resultPath: prefer ?path binding, then fall back to the shape's path
                let result_path = sol
                    .find_solution("path")
                    .and_then(|t| {
                        if let Ok(Object::Iri(iri)) = RDF::term_as_object(t) {
                            Some(SHACLPath::Predicate { pred: iri })
                        } else {
                            None
                        }
                    })
                    .or_else(|| maybe_path.cloned());

                // sh:value: use ?value binding, or fall back to the focus node
                let value = sol
                    .find_solution("value")
                    .and_then(|t| RDF::term_as_object(t).ok())
                    .or_else(|| RDF::term_as_object(focus_node).ok());

                // sh:resultMessage: prefer ?message binding, then self.message.
                // In self.message, replace the {?varName} and {$varName} blocks with the SELECT result values.
                // If the query does not select $this, use the focus node as the value of $this.
                let message = if let Some(msg_term) = sol.find_solution("message") {
                    MessageMap::from(format!("{msg_term}"))
                } else {
                    let resolve = |name: &str| {
                        let term = sol
                            .find_solution(name)
                            .or_else(|| (name == "this").then_some(focus_node))?;
                        RDF::term_as_object(term).ok().map(|obj| object_to_message_value(&obj))
                    };
                    self.message().map(|m| m.interpolate(resolve)).unwrap_or_default()
                };

                any_violation = true;
                outcome.push_violation(
                    ValidationResult::new(result_focus, constraint_component.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(result_path)
                        .with_value(value)
                        .with_message(message),
                );
            }

            if !any_violation {
                let focus_obj = RDF::term_as_object(focus_node)?;
                outcome.push_evidence(
                    Evidence::new(focus_obj, constraint_component.clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned()),
                );
            }
        }

        Ok(outcome)
    }
}

/// Runs `select` with `?this` pre-bound to `focus_node`.
///
/// A `VALUES` clause binds IRIs and literals. SPARQL has no syntax for a given blank node, so
/// blank nodes need a store that pre-binds variables.
#[cfg(feature = "sparql")]
fn select_for_focus<RDF: QueryRDF>(
    store: &RDF,
    prefix_header: &str,
    select: &str,
    focus_node: &RDF::Term,
) -> Result<Result<QuerySolutions<RDF>, RDF::Err>, ValidationError> {
    if focus_node.is_blank_node() {
        return store
            .query_select_prebound(&format!("{prefix_header}{select}"), &[("this", focus_node)])
            .ok_or_else(|| {
                ValidationError::QueryError(format!(
                    "cannot pre-bind $this to the blank node {focus_node}: the data store cannot pre-bind variables"
                ))
            });
    }
    let values_clause = format!("VALUES ?this {{ {focus_node} }}");
    let query_body = inject_values_into_where(select, &values_clause);
    Ok(store.query_select(&format!("{prefix_header}{query_body}")))
}

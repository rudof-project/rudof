use crate::error::ValidationError;
use crate::ir::{IRComponent, IRShape};
use crate::types::{MessageMap, Severity, object_to_message_value};
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome, ValidationResult};
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::query::{QueryRDF, QuerySolutions};
use rudof_rdf::rdf_core::term::Object;

/// The results of a constraint whose violations are the solutions of a `SELECT` query.
///
/// `select` runs the query for a focus node. `message` gives the message of a solution without a
/// `?message`, from the text of each variable.
pub(super) fn validate_select<RDF: QueryRDF>(
    component: &IRComponent,
    shape: &IRShape,
    severity: &Severity,
    value_nodes: &ValueNodes<RDF>,
    maybe_path: Option<&SHACLPath>,
    select: impl Fn(&RDF::Term) -> Result<QuerySolutions<RDF>, String>,
    message: impl Fn(&dyn Fn(&str) -> Option<String>) -> MessageMap,
) -> Result<ValidationOutcome, ValidationError> {
    let constraint_component = Object::Iri(component.into());
    let mut outcome = ValidationOutcome::new();

    for (focus_node, _) in value_nodes.iter() {
        let solutions =
            select(focus_node).map_err(|e| ValidationError::QueryError(format!("SELECT query failed: {e}")))?;

        let mut any_violation = false;
        for sol in solutions.iter() {
            // A binding of ?failure = true signals a constraint failure
            if let Some(failure_term) = sol.find_solution("failure")
                && let Ok(Object::Literal(failure)) = RDF::term_as_object(failure_term)
                && failure.as_bool() == Some(true)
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

            // sh:resultMessage: prefer ?message binding, then the message of the constraint. Its
            // {?varName} and {$varName} blocks have the SELECT result values.
            // If the query does not select $this, use the focus node as the value of $this.
            let message = if let Some(msg_term) = sol.find_solution("message") {
                MessageMap::from(format!("{msg_term}"))
            } else {
                message(&|name| {
                    let term = sol
                        .find_solution(name)
                        .or_else(|| (name == "this").then_some(focus_node))?;
                    RDF::term_as_object(term).ok().map(|obj| object_to_message_value(&obj))
                })
            };

            any_violation = true;
            outcome.push_violation(
                ValidationResult::new(result_focus, constraint_component.clone(), severity.clone())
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

use crate::error::IRError;
use crate::ir::IRSchema;
use crate::ir::error::NodeExprEvalError;
use crate::ir::node_expr::IRNodeExpr;
use crate::ir::node_exprs::{has_blank_node, values_clause};
use crate::sparql_functions::SparqlFunction;
use crate::sparql_functions::native::{Native, apply};
use crate::sparql_functions::values::{boolean, effective_boolean_value};
use crate::validator::engine::Engine;
use rudof_rdf::rdf_core::NeighsRDF;
use std::collections::HashMap;
use std::fmt::{Debug, Display, Formatter};

/// A function of SPARQL applied to the values of other node expressions.
///
/// https://www.w3.org/TR/shacl12-node-expr/#sparql-function-evaluation
#[derive(Debug, Clone)]
pub struct Function {
    function: SparqlFunction,
    arguments: Vec<IRNodeExpr>,
}

impl Function {
    pub fn new(function: SparqlFunction, arguments: Vec<IRNodeExpr>) -> Self {
        Self { function, arguments }
    }

    pub fn function(&self) -> SparqlFunction {
        self.function
    }

    pub fn arguments(&self) -> &[IRNodeExpr] {
        &self.arguments
    }

    /// Whether the same arguments always give the same value.
    pub(crate) fn is_deterministic(&self) -> bool {
        !matches!(
            self.function,
            SparqlFunction::BNode | SparqlFunction::Rand | SparqlFunction::Uuid | SparqlFunction::StrUuid
        )
    }

    pub fn evaluate<Rdf: NeighsRDF + Debug>(
        &self,
        store: &Rdf,
        focus: &Rdf::Term,
        scope: &HashMap<String, Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        ir: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        // An argument without values is unbound
        let mut argument = |i: usize| -> Result<Option<Rdf::Term>, IRError> {
            let Some(expr) = self.arguments.get(i) else {
                return Ok(None);
            };
            let mut values = expr.evaluate(store, focus, scope, runner, ir)?;
            if values.len() > 1 {
                return Err(NodeExprEvalError::MultipleArgumentNodes {
                    expr: self.function.to_string(),
                    arg: (i + 1).to_string(),
                    found: values.len(),
                }
                .into());
            }
            Ok(values.pop())
        };
        // These functions accept an argument that is unbound or an error
        match self.function {
            SparqlFunction::Bound => {
                let is_bound = argument(0)?.is_some();
                return Ok(vec![boolean::<Rdf>(is_bound)]);
            },
            SparqlFunction::Coalesce => {
                for i in 0..self.arguments.len() {
                    if let Some(value) = recover(argument(i))? {
                        return Ok(vec![value]);
                    }
                }
                return Err(self.error::<Rdf>(&[]));
            },
            SparqlFunction::If => {
                let condition = argument(0)?.and_then(|value| effective_boolean_value::<Rdf>(&value));
                let selected = match condition {
                    Some(true) => argument(1)?,
                    Some(false) => argument(2)?,
                    None => None,
                };
                return selected.map(|value| vec![value]).ok_or_else(|| self.error::<Rdf>(&[]));
            },
            SparqlFunction::LogicalAnd | SparqlFunction::LogicalOr => {
                // The value that decides the result, also if the other one is an error
                let decisive = self.function == SparqlFunction::LogicalOr;
                let mut has_error = false;
                for i in 0..self.arguments.len() {
                    match recover(argument(i))?.and_then(|value| effective_boolean_value::<Rdf>(&value)) {
                        Some(value) if value == decisive => return Ok(vec![boolean::<Rdf>(decisive)]),
                        Some(_) => {},
                        None => has_error = true,
                    }
                }
                return if has_error {
                    Err(self.error::<Rdf>(&[]))
                } else {
                    Ok(vec![boolean::<Rdf>(!decisive)])
                };
            },
            _ => {},
        }
        // An error in an argument goes before an unbound one
        let arguments = (0..self.arguments.len())
            .map(&mut argument)
            .collect::<Result<Vec<_>, _>>()?;
        let Some(arguments) = arguments.into_iter().collect::<Option<Vec<_>>>() else {
            return Ok(Vec::new());
        };
        match apply::<Rdf>(self.function, &arguments)? {
            Native::Value(value) => Ok(vec![value]),
            Native::Error => Err(self.error::<Rdf>(&arguments)),
            Native::Unknown => self.apply_with_sparql(&arguments, store, runner),
        }
    }

    fn apply_with_sparql<Rdf: NeighsRDF + Debug>(
        &self,
        arguments: &[Rdf::Term],
        store: &Rdf,
        runner: &mut dyn Engine<Rdf>,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let names: Vec<_> = (0..arguments.len()).map(|i| format!("argument{i}")).collect();
        let bindings: Vec<_> = names.iter().map(String::as_str).zip(arguments).collect();
        let variables: Vec<_> = names.iter().map(|name| format!("?{name}")).collect();
        let expression = self.function.to_sparql(&variables);
        let values = if has_blank_node::<Rdf>(&bindings)? {
            let query = format!("SELECT ({expression} AS ?result) WHERE {{ }}");
            runner.select_values_prebound(store, &query, &bindings)?
        } else {
            let values = if bindings.is_empty() {
                String::new()
            } else {
                values_clause(&bindings)
            };
            let query = format!("SELECT ({expression} AS ?result) WHERE {{ {values} }}");
            runner.select_values(store, &query)?
        };
        // An error leaves the variable without a value
        if values.is_empty() {
            return Err(self.error::<Rdf>(arguments));
        }
        Ok(values)
    }

    fn error<Rdf: NeighsRDF>(&self, arguments: &[Rdf::Term]) -> IRError {
        let arguments: Vec<_> = if arguments.is_empty() {
            self.arguments.iter().map(ToString::to_string).collect()
        } else {
            arguments.iter().map(ToString::to_string).collect()
        };
        NodeExprEvalError::SparqlFunction {
            function: self.function.to_string(),
            arguments: arguments.join(", "),
        }
        .into()
    }
}

impl Display for Function {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let arguments: Vec<_> = self.arguments.iter().map(ToString::to_string).collect();
        write!(f, "{}({})", self.function, arguments.join(", "))
    }
}

/// An argument that is an error is as an unbound one for some functions. The limit of steps is not an
/// error of the expression.
fn recover<T>(value: Result<Option<T>, IRError>) -> Result<Option<T>, IRError> {
    match value {
        Err(IRError::NodeExprEvalError(error)) if matches!(*error, NodeExprEvalError::TooManySteps(_)) => {
            Err(IRError::NodeExprEvalError(error))
        },
        Err(_) => Ok(None),
        value => value,
    }
}

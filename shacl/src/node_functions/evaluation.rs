use crate::error::IRError;
use crate::ir::IRSchema;
use crate::ir::error::NodeExprEvalError;
use crate::ir::node_expr::IRNodeExpr;
use crate::ir::node_exprs::single_node;
use crate::node_functions::{ArgKey, Arguments, Scope};
use crate::validator::engine::Engine;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::NeighsRDF;
use std::fmt::{Debug, Display, Formatter};
use std::sync::Arc;

/// Calls inside other calls. A function can call itself, for example in a branch of `shnex:if`.
const MAX_CALL_DEPTH: usize = 64;

/// A call to a custom function.
///
/// https://www.w3.org/TR/shacl12-node-expr/#custom-node-expressions
#[derive(Debug, Clone)]
pub struct FunctionCall {
    function: IriS,
    arguments: Arc<Arguments<IRNodeExpr>>,
}

impl FunctionCall {
    pub fn new(function: IriS, arguments: Arguments<IRNodeExpr>) -> Self {
        Self {
            function,
            arguments: arguments.into(),
        }
    }

    pub fn function(&self) -> &IriS {
        &self.function
    }

    pub fn arguments(&self) -> &Arguments<IRNodeExpr> {
        &self.arguments
    }

    pub fn evaluate<Rdf: NeighsRDF + Debug>(
        &self,
        store: &Rdf,
        focus: &Rdf::Term,
        scope: &Scope<Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        ir: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let function = ir
            .node_function(&self.function)
            .ok_or_else(|| NodeExprEvalError::UnknownFunction(self.function.to_string()))?;

        let (scope, is_list) = match self.arguments.as_ref() {
            Arguments::Named(_) => (Scope::with_exprs(self.arguments.clone()), false),
            Arguments::List(exprs) => {
                // All of them, because an error in an argument goes before an unbound one
                let mut values = Vec::new();
                for (i, expr) in exprs.iter().enumerate() {
                    let nodes = expr.evaluate(store, focus, scope, runner, ir)?;
                    values.push(single_node(nodes, &self.function, i)?);
                }
                let Some(values) = values.into_iter().collect() else {
                    return Ok(Vec::new());
                };
                (Scope::with_values(values), true)
            },
        };

        let state = runner.node_expr_state();
        if state.calls >= MAX_CALL_DEPTH {
            return Err(NodeExprEvalError::TooManyCalls(MAX_CALL_DEPTH).into());
        }
        state.calls += 1;
        let nodes = crate::with_stack(|| function.body.evaluate(store, focus, &scope, runner, ir));
        runner.node_expr_state().calls -= 1;

        let nodes = nodes?;
        if is_list && nodes.len() > 1 {
            return Err(NodeExprEvalError::MultipleFunctionNodes {
                function: self.function.to_string(),
                found: nodes.len(),
            }
            .into());
        }
        Ok(nodes)
    }
}

impl Display for FunctionCall {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}({})", self.function, self.arguments)
    }
}

/// `shnex:arg`: an argument of the custom function whose body has the expression.
///
/// https://www.w3.org/TR/shacl12-node-expr/#ArgExpression
#[derive(Debug, Clone)]
pub struct Arg {
    key: ArgKey,
}

impl Arg {
    pub fn new(key: ArgKey) -> Self {
        Self { key }
    }

    pub fn key(&self) -> &ArgKey {
        &self.key
    }

    pub fn evaluate<Rdf: NeighsRDF + Debug>(
        &self,
        store: &Rdf,
        focus: &Rdf::Term,
        scope: &Scope<Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        ir: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        match &self.key {
            ArgKey::Index(index) => {
                let value = usize::try_from(*index).ok().and_then(|index| scope.value(index));
                Ok(value.cloned().into_iter().collect())
            },
            ArgKey::Parameter(name) => match scope.exprs().and_then(|exprs| exprs.named(name)) {
                Some(expr) => expr.evaluate(store, focus, &Scope::new(), runner, ir),
                None => Ok(Vec::new()),
            },
        }
    }
}

impl Display for Arg {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Arg({})", self.key)
    }
}

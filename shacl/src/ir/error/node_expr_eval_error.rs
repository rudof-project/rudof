use crate::ir::node_exprs::{IfExpression, Var};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum NodeExprEvalError {
    #[error("The shnex:var value ({0}) is invalid, it must be a non-empty string")]
    EmptyVar(Var),

    #[error("The IfExpression ({0}) is invalid, shnex:else or shnex:then required")]
    IfBodyError(IfExpression),

    #[error("There is no focus node, but the expression ({0}) needs one")]
    MissingFNode(String),

    #[error("The focus node expression for ({0}) must evaluate to exactly one node, but got {1}")]
    MultipleFocusNodes(String, usize),

    #[error("The {arg} argument of {expr} must evaluate to at most one node, but got {found}")]
    MultipleArgumentNodes { expr: String, arg: String, found: usize },

    #[error("The SPARQL function {function} has an error for the arguments ({arguments})")]
    SparqlFunction { function: String, arguments: String },

    #[error("The class of an instancesOf expression must be an IRI, but got: {0}")]
    ClassNotIri(String),

    #[error("Expected a numeric literal, but got: {0}")]
    NotNumeric(String),

    #[error("Evaluating the node expression for one focus node took more than {0} steps")]
    TooManySteps(usize),

    #[error("The shapes graph does not declare the function {0}")]
    UnknownFunction(String),

    #[error("The function {function} must give at most one node, but its body gives {found}")]
    MultipleFunctionNodes { function: String, found: usize },

    #[error("The evaluation of a custom function has more than {0} calls inside other calls")]
    TooManyCalls(usize),

    #[error("{0} depends on itself through sh:deactivated")]
    CyclicNodesMatching(String),

    #[error("A SPARQL node expression cannot bind a blank node: the data graph cannot pre-bind variables")]
    SparqlPrebindingUnsupported,

    #[error("A SPARQL node expression cannot run on a scope with a variable named this")]
    SparqlThisInScope,

    #[error("SPARQL node expressions need a data graph that answers SPARQL queries")]
    SparqlUnsupported,

    #[error("The SPARQL query of a node expression failed: {0}")]
    SparqlQuery(String),

    #[error("The SPARQL query of a node expression must project exactly one variable, but it projects {0}")]
    SparqlProjection(usize),
}

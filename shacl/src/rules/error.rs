use thiserror::Error;

/// A failure of the execution of a rule set.
#[derive(Debug, Error)]
pub enum RulesError {
    #[error("Error reading the base graph: {0}")]
    BaseGraph(String),

    #[error("The rule {rule} has no supported rule type. Its types are: {types}")]
    UnsupportedRuleType { rule: String, types: String },

    #[error("The rule {rule} is not well-formed: {msg}")]
    InvalidRule { rule: String, msg: String },

    #[error("Unsupported rule processor {processor} at {node}")]
    UnsupportedRuleProcessor { node: String, processor: String },

    #[error("{0} is not a rule set of the shapes graph")]
    UnknownRuleSet(String),

    #[error("Error computing the focus nodes of the rule {rule}: {msg}")]
    FocusNodes { rule: String, msg: String },

    #[error("Error evaluating a node expression of the rule {rule}: {msg}")]
    NodeExpr { rule: String, msg: String },

    #[error("Error executing the SPARQL query of the rule {rule}: {msg}")]
    Sparql { rule: String, msg: String },

    #[error("The SPARQL rule {0} needs the `sparql` feature of the shacl crate")]
    SparqlNotEnabled(String),

    #[error("Error computing the expected derived triples: {0}")]
    DerivedTriples(String),

    #[error("The rules did not reach a fixpoint after {0} iterations")]
    MaxIterations(usize),
}

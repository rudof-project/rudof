use crate::ast::{Rule, TriplePattern};
use prefixmap::PrefixMap;

/// `DATA { ... }`: triples without variables that are part of the input.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DataBlock {
    pub triples: Vec<TriplePattern>,
}

/// A SPARQL-RL rule set.
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    /// The last base IRI declared, if any.
    pub base: Option<String>,
    /// The prefixes declared. A later declaration of a prefix replaces an earlier one.
    pub prefixmap: PrefixMap,
    /// The `VERSION` labels, in order.
    pub versions: Vec<String>,
    /// The IRIs of the `IMPORTS` declarations.
    pub imports: Vec<String>,
    pub rules: Vec<Rule>,
    pub data: Vec<DataBlock>,
}

impl RuleSet {
    pub fn new() -> Self {
        RuleSet::default()
    }
}

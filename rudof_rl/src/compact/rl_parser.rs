use crate::ast::RuleSet;
use crate::compact::ParseError;

/// Parser for SPARQL-RL rule sets.
pub struct RuleSetParser;

impl RuleSetParser {
    /// Parses a rule set. `base` resolves relative IRIs.
    pub fn parse(_src: &str, _base: Option<&str>) -> Result<RuleSet, ParseError> {
        Err(ParseError::Custom {
            msg: "the SPARQL-RL parser is not implemented yet".to_owned(),
        })
    }
}

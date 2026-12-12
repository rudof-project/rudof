use crate::ast::{RuleElement, TermPattern, TriplePattern};

/// `RULE id? { head } WHERE GROUND? { body }`.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// The IRI that identifies the rule, if any.
    pub id: Option<String>,
    /// The triple templates of the head.
    pub head: Vec<TriplePattern>,
    pub body: Vec<RuleElement>,
    /// `WHERE GROUND`: the body matches the base graph only.
    pub ground: bool,
}

impl Rule {
    /// A run-once rule is evaluated exactly once in its stratum.
    pub fn is_run_once(&self) -> bool {
        self.body
            .iter()
            .any(|e| matches!(e, RuleElement::Assignment { .. } | RuleElement::Group { .. }))
            || self.head.iter().any(|t| {
                t.has_blank_nodes()
                    || t.terms()
                        .into_iter()
                        .any(|term| matches!(term, TermPattern::Triple(tt) if tt.has_vars()))
            })
    }
}

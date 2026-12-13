use crate::ast::ASTNodeExpr;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rust_decimal::Decimal;
use std::collections::HashMap;

/// The SHACL inference rules of a shapes graph.
///
/// See <https://www.w3.org/TR/shacl12-inference-rules/>.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ASTRules {
    /// Every rule of the shapes graph, the default rule set, sorted by node.
    pub rules: Vec<ASTRule>,
    /// The rule sets, the SHACL instances of `sh:RuleSet`.
    pub rule_sets: HashMap<Object, ASTRuleSet>,
    /// The values of `sh:entailment` in the shapes graph.
    pub entailments: Vec<Object>,
}

impl ASTRules {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

/// A SHACL rule.
#[derive(Debug, Clone, PartialEq)]
pub struct ASTRule {
    pub id: Object,
    pub kind: ASTRuleKind,
    /// The shapes that link to the rule with `sh:rule`. The rule is a global rule if there is none.
    pub shapes: Vec<Object>,
    pub deactivated: bool,
    pub layer: Decimal,
    pub order: Decimal,
    pub run_once: bool,
    pub conditions: Vec<Object>,
    pub expected_predicates: Vec<IriS>,
    pub rule_processors: Vec<Object>,
}

impl ASTRule {
    pub fn new(id: Object, kind: ASTRuleKind) -> Self {
        Self {
            id,
            kind,
            shapes: Vec::new(),
            deactivated: false,
            layer: Decimal::ZERO,
            order: Decimal::ZERO,
            run_once: false,
            conditions: Vec::new(),
            expected_predicates: Vec::new(),
            rule_processors: Vec::new(),
        }
    }

    pub fn is_global(&self) -> bool {
        self.shapes.is_empty()
    }
}

/// The rule type of a rule.
#[derive(Debug, Clone, PartialEq)]
pub enum ASTRuleKind {
    /// A `sh:SPARQLRule`, or a rule whose type is a SPARQL rule template.
    Sparql(SparqlRuleQuery),
    /// A `sh:TripleRule`. An absent node expression stands for the focus node.
    Triple(Box<TripleRuleExprs<ASTNodeExpr>>),
    /// A rule of a supported type that is not well-formed, which fails when it is executed.
    Invalid(String),
    /// A rule with no supported rule type, which fails when it is executed.
    Unsupported(Vec<Object>),
}

/// The node expressions of a triple rule. An absent one stands for the focus node.
#[derive(Debug, Clone, PartialEq)]
pub struct TripleRuleExprs<E> {
    pub subject: Option<E>,
    pub predicate: Option<E>,
    pub object: Option<E>,
}

/// The CONSTRUCT query of a SPARQL rule, with its prefixes and pre-bound parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct SparqlRuleQuery {
    /// The query, with its `PREFIX` declarations.
    pub query: String,
    /// The template parameters with a value in the rule, as variable names and values.
    pub bindings: Vec<(String, Object)>,
}

/// A `sh:RuleSet`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ASTRuleSet {
    pub rules: Vec<Object>,
    pub includes: Vec<Object>,
    pub rule_processors: Vec<Object>,
}

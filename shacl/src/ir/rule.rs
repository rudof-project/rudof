use crate::ast::{ASTRule, ASTRuleKind, ASTRuleSet, ASTSchema, SparqlRuleQuery, TripleRuleExprs};
use crate::ir::{IRNodeExpr, IRSchema, ShapeLabelIdx};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rust_decimal::Decimal;
use std::collections::HashMap;

/// The SHACL inference rules of a shapes graph, compiled.
#[derive(Debug, Clone, Default)]
pub struct IRRules {
    /// Every rule of the shapes graph, which make up the default rule set.
    pub rules: Vec<IRRule>,
    pub rule_sets: HashMap<Object, ASTRuleSet>,
    /// The values of `sh:entailment` in the shapes graph.
    pub entailments: Vec<Object>,
}

impl IRRules {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

/// A compiled SHACL rule.
#[derive(Debug, Clone)]
pub struct IRRule {
    pub id: Object,
    pub kind: IRRuleKind,
    /// The shapes that link to the rule. The rule is a global rule if there is none.
    pub shapes: Vec<ShapeLabelIdx>,
    pub deactivated: bool,
    pub layer: Decimal,
    pub order: Decimal,
    pub run_once: bool,
    pub conditions: Vec<ShapeLabelIdx>,
    pub expected_predicates: Vec<IriS>,
    pub rule_processors: Vec<Object>,
}

impl IRRule {
    pub fn is_global(&self) -> bool {
        self.shapes.is_empty()
    }
}

#[derive(Debug, Clone)]
pub enum IRRuleKind {
    Sparql(SparqlRuleQuery),
    /// An absent node expression stands for the focus node.
    Triple(Box<TripleRuleExprs<IRNodeExpr>>),
    /// A rule that is not well-formed, which fails when it is executed.
    Invalid(String),
    /// A rule with no supported rule type, which fails when it is executed.
    Unsupported(Vec<Object>),
}

impl IRRules {
    pub(crate) fn compile(ast: &ASTSchema, ir: &mut IRSchema) -> Self {
        let rules = ast.rules();
        Self {
            rules: rules.rules.iter().map(|rule| IRRule::compile(rule, ast, ir)).collect(),
            rule_sets: rules.rule_sets.clone(),
            entailments: rules.entailments.clone(),
        }
    }
}

impl IRRule {
    fn compile(rule: &ASTRule, ast: &ASTSchema, ir: &mut IRSchema) -> Self {
        let mut kind = match &rule.kind {
            ASTRuleKind::Sparql(query) => {
                ir.record_service(&query.query);
                IRRuleKind::Sparql(query.clone())
            },
            ASTRuleKind::Triple(exprs) => {
                let mut compile = |expr: &Option<_>| expr.as_ref().map(|e| IRNodeExpr::compile(e, ast, ir)).transpose();
                match (
                    compile(&exprs.subject),
                    compile(&exprs.predicate),
                    compile(&exprs.object),
                ) {
                    (Ok(subject), Ok(predicate), Ok(object)) => IRRuleKind::Triple(Box::new(TripleRuleExprs {
                        subject,
                        predicate,
                        object,
                    })),
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => IRRuleKind::Invalid(e.to_string()),
                }
            },
            ASTRuleKind::Invalid(msg) => IRRuleKind::Invalid(msg.clone()),
            ASTRuleKind::Unsupported(types) => IRRuleKind::Unsupported(types.clone()),
        };

        let mut shape_idx = |id: &Object, kind: &mut IRRuleKind| match ir.register_shape(id, None, ast) {
            Ok(idx) => Some(idx),
            Err(e) => {
                *kind = IRRuleKind::Invalid(format!("{id} is not a well-formed shape: {e}"));
                None
            },
        };
        let shapes = rule.shapes.iter().filter_map(|s| shape_idx(s, &mut kind)).collect();
        let conditions = rule.conditions.iter().filter_map(|c| shape_idx(c, &mut kind)).collect();

        Self {
            id: rule.id.clone(),
            kind,
            shapes,
            deactivated: rule.deactivated,
            layer: rule.layer,
            order: rule.order,
            run_once: rule.run_once,
            conditions,
            expected_predicates: rule.expected_predicates.clone(),
            rule_processors: rule.rule_processors.clone(),
        }
    }
}

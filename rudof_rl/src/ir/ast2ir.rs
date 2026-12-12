//! Compiles the AST of a rule into its IR.

use crate::ast::{Expression, Rule, RuleElement, TermPattern, TriplePattern, Var};
use crate::ir::rule_ir::*;
use std::collections::HashMap;

/// Compiles a well-formed rule. `label` names the rule in messages.
pub(crate) fn compile_rule(rule: &Rule, label: String) -> RuleIR {
    let mut c = RuleCompiler::default();
    let body = c.elements(&rule.body);
    let head = rule.head.iter().map(|t| c.template(t)).collect();
    RuleIR {
        label,
        head,
        body,
        ground: rule.ground,
        run_once: rule.is_run_once(),
        slots: c.slots,
        head_blank_nodes: c.head_blank_nodes.len(),
    }
}

#[derive(Default)]
struct RuleCompiler {
    slots: Vec<String>,
    by_name: HashMap<String, Slot>,
    head_blank_nodes: HashMap<String, usize>,
}

impl RuleCompiler {
    fn slot(&mut self, name: String) -> Slot {
        if let Some(slot) = self.by_name.get(&name) {
            return *slot;
        }
        let slot = self.slots.len();
        self.slots.push(name.clone());
        self.by_name.insert(name, slot);
        slot
    }

    fn var(&mut self, v: &Var) -> Slot {
        self.slot(format!("?{}", v.name()))
    }

    fn elements(&mut self, elements: &[RuleElement]) -> Vec<ElementIR> {
        elements.iter().map(|e| self.element(e)).collect()
    }

    fn element(&mut self, element: &RuleElement) -> ElementIR {
        match element {
            RuleElement::Triple(t) => ElementIR::Triple(self.pattern(t)),
            RuleElement::Filter(e) => ElementIR::Filter(self.expression(e)),
            RuleElement::Negation { ground, inner } => ElementIR::Negation {
                ground: *ground,
                inner: self.elements(inner),
            },
            RuleElement::Assignment { var, expr } => {
                let expr = self.expression(expr);
                ElementIR::Assignment {
                    var: self.var(var),
                    expr,
                }
            },
            RuleElement::Group {
                keys,
                pattern,
                aggregations,
            } => {
                let keys = keys.iter().map(|k| self.var(k)).collect();
                let pattern = self.elements(pattern);
                let aggregations = aggregations
                    .iter()
                    .map(|a| AggregationIR {
                        argument: a.aggregate.argument.as_ref().map(|v| self.var(v)),
                        var: self.var(&a.var),
                        function: a.aggregate.function,
                        distinct: a.aggregate.distinct,
                    })
                    .collect();
                ElementIR::Group {
                    keys,
                    pattern,
                    aggregations,
                }
            },
        }
    }

    fn expression(&mut self, e: &Expression<Var>) -> Expression<Slot> {
        let result: Result<_, ()> = e.try_map_vars(&mut |v| Ok(self.var(v)));
        result.unwrap_or_else(|()| unreachable!())
    }

    fn pattern(&mut self, t: &TriplePattern) -> TriplePatternIR {
        TriplePatternIR {
            subject: self.pattern_term(&t.subject),
            predicate: self.pattern_term(&t.predicate),
            object: self.pattern_term(&t.object),
        }
    }

    fn pattern_term(&mut self, t: &TermPattern) -> PatternTerm {
        match t {
            TermPattern::Var(v) => PatternTerm::Var(self.var(v)),
            // A blank node of the body acts as a variable.
            TermPattern::BlankNode(b) => PatternTerm::Var(self.slot(format!("_:{b}"))),
            TermPattern::Triple(t) => PatternTerm::Triple(Box::new(self.pattern(t))),
            other => PatternTerm::Const(other.as_ground_term().unwrap_or_else(|| unreachable!())),
        }
    }

    fn template(&mut self, t: &TriplePattern) -> TripleTemplateIR {
        TripleTemplateIR {
            subject: self.template_term(&t.subject),
            predicate: self.template_term(&t.predicate),
            object: self.template_term(&t.object),
        }
    }

    fn template_term(&mut self, t: &TermPattern) -> TemplateTerm {
        match t {
            TermPattern::Var(v) => TemplateTerm::Var(self.var(v)),
            TermPattern::BlankNode(b) => {
                let next = self.head_blank_nodes.len();
                TemplateTerm::BlankNode(*self.head_blank_nodes.entry(b.clone()).or_insert(next))
            },
            TermPattern::Triple(t) => TemplateTerm::Triple(Box::new(self.template(t))),
            other => TemplateTerm::Const(other.as_ground_term().unwrap_or_else(|| unreachable!())),
        }
    }
}

//! The well-formedness conditions of the specification.

use crate::ast::{Rule, RuleElement, RuleSet, Var};
use crate::ir::CompileError;
use std::collections::BTreeSet;

type Vars = BTreeSet<Var>;

/// Checks that every rule of the rule set is a well-formed rule.
pub fn check_rule_set(rule_set: &RuleSet) -> Result<(), CompileError> {
    for (n, rule) in rule_set.rules.iter().enumerate() {
        check_rule(rule).map_err(|reason| CompileError::NotWellFormed {
            rule: rule_label(rule, n),
            reason,
        })?;
    }
    Ok(())
}

/// A name for a rule in messages: its IRI, or its position.
pub(crate) fn rule_label(rule: &Rule, n: usize) -> String {
    match &rule.id {
        Some(id) => format!("<{id}>"),
        None => format!("#{}", n + 1),
    }
}

fn check_rule(rule: &Rule) -> Result<(), String> {
    let (in_scope, _) = check_sequence(&rule.body, &Vars::new(), &Vars::new())?;
    check_localized_blank_nodes(&rule.body)?;
    for template in &rule.head {
        for v in template.vars() {
            if !in_scope.contains(&v) {
                return Err(format!("the head variable {v} has no value in the body"));
            }
        }
    }
    Ok(())
}

fn show(vars: impl IntoIterator<Item = Var>) -> String {
    vars.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")
}

/// Checks that a sequence of rule elements is well formed, given the
/// variables in scope `v0` and in use `u0`. Returns `inScope(S, V0)` and
/// `inUse(S, V0, U0)`.
fn check_sequence(elements: &[RuleElement], v0: &Vars, u0: &Vars) -> Result<(Vars, Vars), String> {
    let mut v = v0.clone();
    let mut u = u0.clone();
    for element in elements {
        match element {
            RuleElement::Triple(t) => {
                let vars = t.vars();
                let reused: Vars = vars.intersection(&u).cloned().collect();
                if !reused.is_empty() {
                    return Err(format!("the triple pattern {t} uses {} out of scope", show(reused)));
                }
                v.extend(vars);
            },
            RuleElement::Filter(expr) => {
                let missing: Vars = expr.vars().difference(&v).cloned().collect();
                if !missing.is_empty() {
                    return Err(format!("the filter uses {}, which has no value there", show(missing)));
                }
            },
            RuleElement::Assignment { var, expr } => {
                let missing: Vars = expr.vars().difference(&v).cloned().collect();
                if !missing.is_empty() {
                    return Err(format!("SET {var} uses {}, which has no value there", show(missing)));
                }
                if v.contains(var) || u.contains(var) {
                    return Err(format!("SET assigns {var}, which is already used"));
                }
                v.insert(var.clone());
            },
            RuleElement::Negation { inner, .. } => {
                let (vn, un) = check_sequence(inner, &v, &u)?;
                // The variables of the negation do not have a value after it.
                u.extend(vn.union(&un).filter(|x| !v.contains(*x)).cloned().collect::<Vec<_>>());
            },
            RuleElement::Group {
                keys,
                pattern,
                aggregations,
            } => {
                let keys: Vars = keys.iter().cloned().collect();
                let gk: Vars = keys.intersection(&v).cloned().collect();
                let gu: Vars = u.union(&v.difference(&keys).cloned().collect()).cloned().collect();
                let (vg, ug) = check_sequence(pattern, &gk, &gu)?;
                for key in &keys {
                    if !vg.contains(key) {
                        return Err(format!("the group key {key} has no value in the group pattern"));
                    }
                }
                let mut seen = Vars::new();
                for a in aggregations {
                    if v.contains(&a.var) || u.contains(&a.var) || vg.contains(&a.var) || ug.contains(&a.var) {
                        return Err(format!("the aggregation variable {} is already used", a.var));
                    }
                    if !seen.insert(a.var.clone()) {
                        return Err(format!("the aggregation variable {} is assigned twice", a.var));
                    }
                    if let Some(arg) = &a.aggregate.argument
                        && !vg.contains(arg)
                    {
                        return Err(format!(
                            "the aggregation argument {arg} has no value in the group pattern"
                        ));
                    }
                }
                let mut v_out = v.clone();
                v_out.extend(keys.iter().cloned());
                v_out.extend(seen);
                u.extend(
                    vg.union(&ug)
                        .filter(|x| !v_out.contains(*x))
                        .cloned()
                        .collect::<Vec<_>>(),
                );
                v = v_out;
            },
        }
    }
    Ok((v, u))
}

/// Checks that no blank node occurs in more than one triple pattern block.
fn check_localized_blank_nodes(elements: &[RuleElement]) -> Result<(), String> {
    let mut blocks: Vec<BTreeSet<String>> = Vec::new();
    tp_blocks(elements, &mut blocks);
    let mut seen = BTreeSet::new();
    for block in blocks {
        for b in block {
            if !seen.insert(b.clone()) {
                return Err(format!(
                    "the blank node _:{b} is in more than one block of triple patterns"
                ));
            }
        }
    }
    Ok(())
}

/// The blank nodes of each triple pattern block, in order (`tpBlocks`).
fn tp_blocks(elements: &[RuleElement], blocks: &mut Vec<BTreeSet<String>>) {
    let mut current: Option<BTreeSet<String>> = None;
    for element in elements {
        if let RuleElement::Triple(t) = element {
            t.collect_blank_nodes(current.get_or_insert_with(BTreeSet::new));
            continue;
        }
        blocks.extend(current.take());
        match element {
            RuleElement::Negation { inner, .. } => tp_blocks(inner, blocks),
            RuleElement::Group { pattern, .. } => tp_blocks(pattern, blocks),
            _ => {},
        }
    }
    blocks.extend(current);
}

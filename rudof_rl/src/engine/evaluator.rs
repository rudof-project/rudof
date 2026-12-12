//! Evaluation of rules and rule sets (SPARQL 1.2 RL, section "Evaluation").

use crate::ast::AggregateFunction;
use crate::engine::context::EvalContext;
use crate::engine::expression::{Num, ebv, numeric, order};
use crate::engine::graph::Graph;
use crate::ir::{
    AggregationIR, ElementIR, PatternTerm, RuleIR, RuleSetIR, TemplateTerm, TriplePatternIR, TripleTemplateIR,
};
use crate::term::{Term, Triple};
use std::collections::{HashMap, HashSet};

/// A solution mapping: the value of each slot of a rule, if bound.
type Solution = Vec<Option<Term>>;

/// Evaluates a rule set over a base graph `g0` and returns the inference graph.
pub(crate) fn eval_rule_set(rs: &RuleSetIR, base: Option<&str>, g0: &Graph) -> Vec<Triple> {
    let mut used_labels = HashSet::new();
    for t in g0.iter() {
        collect_labels(&Term::from(t.clone()), &mut used_labels);
    }
    for t in rs.data() {
        collect_labels(&Term::from(t.clone()), &mut used_labels);
    }
    let mut ctx = EvalContext::new(base, &used_labels);

    // The blank nodes of DATA blocks are not those of the base graph.
    let mut renamed = HashMap::new();
    let data: Vec<Triple> = rs.data().iter().map(|t| rename(t, &mut renamed, &mut ctx)).collect();

    let mut gi = Vec::new();
    let mut ge = g0.clone();
    for t in data {
        if !g0.contains(&t) && ge.insert(t.clone()) {
            gi.push(t);
        }
    }
    let rules = rs.rules();
    for stratum in rs.strata() {
        for &r in &stratum.once {
            let out = eval_rule(&rules[r], &ge, g0, &mut ctx);
            add_new(out, &mut ge, &mut gi);
        }
        loop {
            let mut finished = true;
            for &r in &stratum.general {
                let out = eval_rule(&rules[r], &ge, g0, &mut ctx);
                if add_new(out, &mut ge, &mut gi) {
                    finished = false;
                }
            }
            if finished {
                break;
            }
        }
    }
    gi
}

/// Adds the triples that are not in `ge` yet to `ge` and `gi`. Returns whether there were any.
fn add_new(out: Vec<Triple>, ge: &mut Graph, gi: &mut Vec<Triple>) -> bool {
    let mut added = false;
    for t in out {
        if ge.insert(t.clone()) {
            gi.push(t);
            added = true;
        }
    }
    added
}

fn collect_labels(t: &Term, labels: &mut HashSet<String>) {
    match t {
        Term::BlankNode(l) => {
            labels.insert(l.clone());
        },
        Term::Triple(t) => {
            collect_labels(&t.subject, labels);
            collect_labels(&t.predicate, labels);
            collect_labels(&t.object, labels);
        },
        _ => {},
    }
}

fn rename(t: &Triple, renamed: &mut HashMap<String, Term>, ctx: &mut EvalContext) -> Triple {
    fn term(t: &Term, renamed: &mut HashMap<String, Term>, ctx: &mut EvalContext) -> Term {
        match t {
            Term::BlankNode(l) => renamed
                .entry(l.clone())
                .or_insert_with(|| ctx.fresh_blank_node())
                .clone(),
            Term::Triple(t) => Term::from(rename(t, renamed, ctx)),
            other => other.clone(),
        }
    }
    Triple::new(
        term(&t.subject, renamed, ctx),
        term(&t.predicate, renamed, ctx),
        term(&t.object, renamed, ctx),
    )
}

/// `evalRule(R, G, GD)`.
fn eval_rule(rule: &RuleIR, g: &Graph, gd: &Graph, ctx: &mut EvalContext) -> Vec<Triple> {
    let seq0 = vec![vec![None; rule.slots.len()]];
    let g = if rule.ground { gd } else { g };
    let seq = eval_elements(&rule.body, seq0, g, gd, ctx);
    let mut out = Vec::new();
    for sol in seq {
        let blank_nodes: Vec<Term> = (0..rule.head_blank_nodes).map(|_| ctx.fresh_blank_node()).collect();
        for template in &rule.head {
            if let Some(t) = subst(template, &sol, &blank_nodes)
                && t.is_valid()
            {
                out.push(t);
            }
        }
    }
    out
}

fn subst(t: &TripleTemplateIR, sol: &Solution, blank_nodes: &[Term]) -> Option<Triple> {
    fn term(t: &TemplateTerm, sol: &Solution, blank_nodes: &[Term]) -> Option<Term> {
        match t {
            TemplateTerm::Var(v) => sol[*v].clone(),
            TemplateTerm::Const(c) => Some(c.clone()),
            TemplateTerm::BlankNode(n) => Some(blank_nodes[*n].clone()),
            TemplateTerm::Triple(t) => {
                let t = subst(t, sol, blank_nodes)?;
                t.is_valid().then(|| Term::from(t))
            },
        }
    }
    Some(Triple::new(
        term(&t.subject, sol, blank_nodes)?,
        term(&t.predicate, sol, blank_nodes)?,
        term(&t.object, sol, blank_nodes)?,
    ))
}

/// `evalRuleElements(B, SEQ, G, GD)`.
fn eval_elements(
    elements: &[ElementIR],
    mut seq: Vec<Solution>,
    g: &Graph,
    gd: &Graph,
    ctx: &mut EvalContext,
) -> Vec<Solution> {
    for element in elements {
        if seq.is_empty() {
            break;
        }
        seq = match element {
            ElementIR::Triple(tp) => seq.iter().flat_map(|sol| graph_match(g, tp, sol)).collect(),
            ElementIR::Filter(expr) => seq
                .into_iter()
                .filter(|sol| {
                    ctx.new_solution();
                    ctx.eval(expr, sol).and_then(|t| ebv(&t)).unwrap_or(false)
                })
                .collect(),
            ElementIR::Negation { ground, inner } => {
                let neg_graph = if *ground { gd } else { g };
                seq.into_iter()
                    .filter(|sol| eval_elements(inner, vec![sol.clone()], neg_graph, gd, ctx).is_empty())
                    .collect()
            },
            ElementIR::Assignment { var, expr } => seq
                .into_iter()
                .filter_map(|mut sol| {
                    ctx.new_solution();
                    let value = ctx.eval(expr, &sol).ok()?;
                    sol[*var] = Some(value);
                    Some(sol)
                })
                .collect(),
            ElementIR::Group {
                keys,
                pattern,
                aggregations,
            } => seq
                .iter()
                .flat_map(|sol| eval_group(keys, pattern, aggregations, sol, g, gd, ctx))
                .collect(),
        };
    }
    seq
}

fn eval_group(
    keys: &[usize],
    pattern: &[ElementIR],
    aggregations: &[AggregationIR],
    sol: &Solution,
    g: &Graph,
    gd: &Graph,
    ctx: &mut EvalContext,
) -> Vec<Solution> {
    let restrict = |s: &Solution| -> Solution {
        let mut r = vec![None; s.len()];
        for &k in keys {
            r[k].clone_from(&s[k]);
        }
        r
    };
    let seqx = eval_elements(pattern, vec![restrict(sol)], g, gd, ctx);
    let mut groups: Vec<(Solution, Vec<Solution>)> = Vec::new();
    let mut index: HashMap<Solution, usize> = HashMap::new();
    if keys.is_empty() {
        index.insert(vec![None; sol.len()], 0);
        groups.push((vec![None; sol.len()], Vec::new()));
    }
    for x in seqx {
        let k = restrict(&x);
        if let Some(&n) = index.get(&k) {
            groups[n].1.push(x);
        } else {
            index.insert(k.clone(), groups.len());
            groups.push((k, vec![x]));
        }
    }
    let mut out = Vec::new();
    'groups: for (k, members) in groups {
        let mut z = sol.clone();
        for &key in keys {
            if z[key].is_none() {
                z[key].clone_from(&k[key]);
            }
        }
        for a in aggregations {
            match aggregate(a, &members) {
                Some(v) => z[a.var] = Some(v),
                None => continue 'groups,
            }
        }
        out.push(z);
    }
    out
}

/// `evalAggregate`. `None` is an error.
fn aggregate(a: &AggregationIR, members: &[Solution]) -> Option<Term> {
    let mut values: Vec<Term> = match a.argument {
        Some(v) => members.iter().filter_map(|m| m[v].clone()).collect(),
        None => Vec::new(),
    };
    if a.distinct {
        let mut seen = HashSet::new();
        values.retain(|v| seen.insert(v.clone()));
    }
    match a.function {
        AggregateFunction::Count => {
            let n = match a.argument {
                Some(_) => values.len(),
                None if a.distinct => members.iter().collect::<HashSet<_>>().len(),
                None => members.len(),
            };
            Some(Num::Integer(i128::try_from(n).ok()?).to_term())
        },
        AggregateFunction::Sum => {
            let mut sum = Num::Integer(0);
            for v in &values {
                sum = Num::add(sum, numeric(v)?)?;
            }
            Some(sum.to_term())
        },
        AggregateFunction::Min => values.into_iter().min_by(order),
        AggregateFunction::Max => values.into_iter().max_by(order),
    }
}

/// The solutions that extend `sol` with the matches of a triple pattern in `g`.
fn graph_match(g: &Graph, tp: &TriplePatternIR, sol: &Solution) -> Vec<Solution> {
    let s = instantiate(&tp.subject, sol);
    let p = instantiate(&tp.predicate, sol);
    let o = instantiate(&tp.object, sol);
    g.candidates(s.as_ref(), p.as_ref(), o.as_ref())
        .filter_map(|t| {
            let mut ext = sol.clone();
            (unify(&tp.subject, &t.subject, &mut ext)
                && unify(&tp.predicate, &t.predicate, &mut ext)
                && unify(&tp.object, &t.object, &mut ext))
            .then_some(ext)
        })
        .collect()
}

/// The term a pattern position stands for, if `sol` fixes it.
fn instantiate(p: &PatternTerm, sol: &Solution) -> Option<Term> {
    match p {
        PatternTerm::Var(v) => sol[*v].clone(),
        PatternTerm::Const(c) => Some(c.clone()),
        PatternTerm::Triple(t) => Some(Term::from(Triple::new(
            instantiate(&t.subject, sol)?,
            instantiate(&t.predicate, sol)?,
            instantiate(&t.object, sol)?,
        ))),
    }
}

fn unify(p: &PatternTerm, t: &Term, sol: &mut Solution) -> bool {
    match p {
        PatternTerm::Var(v) => {
            if let Some(bound) = &sol[*v] {
                return bound == t;
            }
            sol[*v] = Some(t.clone());
            true
        },
        PatternTerm::Const(c) => c == t,
        PatternTerm::Triple(tp) => match t {
            Term::Triple(tt) => {
                unify(&tp.subject, &tt.subject, sol)
                    && unify(&tp.predicate, &tt.predicate, sol)
                    && unify(&tp.object, &tt.object, sol)
            },
            _ => false,
        },
    }
}

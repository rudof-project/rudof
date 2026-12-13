//! The dependency graph of a rule set and its stratification.

use crate::ir::CompileError;
use crate::ir::rule_ir::*;
use crate::term::Term;
use std::collections::{BTreeMap, HashMap};

/// The label of an edge of the dependency graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    /// The depending rule can run again when the other rule infers more triples.
    Open,
    /// The other rule must infer all its triples before the depending rule runs.
    Closed,
}

/// The dependency graph: `(r1, r2) -> kind` when rule `r1` depends on rule `r2`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependencyGraph {
    edges: BTreeMap<(usize, usize), DependencyKind>,
}

impl DependencyGraph {
    pub fn build(rules: &[RuleIR]) -> Self {
        let mut graph = DependencyGraph::default();
        for (r1, rule) in rules.iter().enumerate() {
            if rule.ground {
                continue;
            }
            let mut patterns = Vec::new();
            body_patterns(&rule.body, DependencyKind::Open, &mut patterns);
            for (pattern, mut kind) in patterns {
                if rule.run_once {
                    kind = DependencyKind::Closed;
                }
                for (r2, other) in rules.iter().enumerate() {
                    if other.head.iter().any(|t| matches(pattern, t)) {
                        let e = graph.edges.entry((r1, r2)).or_insert(kind);
                        // A closed dependency overrides an open one.
                        *e = (*e).max(kind);
                    }
                }
            }
        }
        graph
    }

    pub fn edges(&self) -> impl Iterator<Item = (usize, usize, DependencyKind)> + '_ {
        self.edges.iter().map(|((a, b), k)| (*a, *b, *k))
    }

    /// The stratum of each rule, with the algorithm of the specification.
    pub fn strata(&self, num_rules: usize) -> Result<Vec<usize>, CompileError> {
        let limit = num_rules + 1;
        let mut stratum = vec![0; num_rules];
        let mut changed = true;
        while changed {
            changed = false;
            for (p, q, kind) in self.edges() {
                match kind {
                    DependencyKind::Open if stratum[p] < stratum[q] => {
                        stratum[p] = stratum[q];
                        changed = true;
                    },
                    DependencyKind::Closed if stratum[p] <= stratum[q] => {
                        let next = stratum[q] + 1;
                        if next > limit {
                            return Err(CompileError::NotStratifiable {
                                reason: "a cycle of dependencies has a closed dependency".to_owned(),
                            });
                        }
                        stratum[p] = next;
                        changed = true;
                    },
                    _ => {},
                }
            }
        }
        Ok(stratum)
    }
}

/// The triple patterns of a body that create dependencies, with their label.
fn body_patterns<'a>(
    elements: &'a [ElementIR],
    kind: DependencyKind,
    out: &mut Vec<(&'a TriplePatternIR, DependencyKind)>,
) {
    for element in elements {
        match element {
            ElementIR::Triple(t) => out.push((t, kind)),
            ElementIR::Negation { ground: false, inner } | ElementIR::Group { pattern: inner, .. } => {
                body_patterns(inner, DependencyKind::Closed, out);
            },
            _ => {},
        }
    }
}

/// A term during unification. Pattern and template variables are kept apart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum U {
    PatternVar(Slot),
    TemplateVar(Slot),
    Const(Term),
    Triple(Box<[U; 3]>),
}

fn from_pattern(t: &PatternTerm) -> U {
    match t {
        PatternTerm::Var(s) => U::PatternVar(*s),
        PatternTerm::Const(c) => U::Const(c.clone()),
        PatternTerm::Triple(t) => U::Triple(Box::new(t.terms().map(from_pattern))),
    }
}

fn from_template(t: &TemplateTerm) -> U {
    match t {
        TemplateTerm::Var(s) => U::TemplateVar(*s),
        TemplateTerm::Const(c) => U::Const(c.clone()),
        // A fresh blank node equals only itself.
        TemplateTerm::BlankNode(n) => U::Const(Term::BlankNode(format!("%head{n}"))),
        TemplateTerm::Triple(t) => U::Triple(Box::new(t.terms().map(from_template))),
    }
}

/// Whether the template can generate a triple that the pattern matches.
pub(crate) fn matches(pattern: &TriplePatternIR, template: &TripleTemplateIR) -> bool {
    let mut subst = HashMap::new();
    pattern
        .terms()
        .into_iter()
        .zip(template.terms())
        .all(|(p, t)| unify(&from_pattern(p), &from_template(t), &mut subst))
}

fn resolve(u: &U, subst: &HashMap<U, U>) -> U {
    let mut u = u.clone();
    while let Some(next) = subst.get(&u) {
        u = next.clone();
    }
    u
}

fn unify(a: &U, b: &U, subst: &mut HashMap<U, U>) -> bool {
    let a = resolve(a, subst);
    let b = resolve(b, subst);
    if a == b {
        return true;
    }
    match (&a, &b) {
        (U::PatternVar(_) | U::TemplateVar(_), _) => {
            subst.insert(a, b);
            true
        },
        (_, U::PatternVar(_) | U::TemplateVar(_)) => {
            subst.insert(b, a);
            true
        },
        (U::Triple(x), U::Triple(y)) => x.iter().zip(y.iter()).all(|(x, y)| unify(x, y, subst)),
        _ => false,
    }
}

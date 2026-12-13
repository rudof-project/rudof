use crate::ast::{RuleSet, TermPattern};
use crate::ir::ast2ir::compile_rule;
use crate::ir::well_formed::{check_rule_set, rule_label};
use crate::ir::{CompileError, DependencyGraph, RuleIR};
use crate::term::{Term, Triple};
use prefixmap::PrefixMap;

/// A stratification layer: the indexes of its run-once rules and of its
/// general rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stratum {
    pub once: Vec<usize>,
    pub general: Vec<usize>,
}

/// A compiled rule set, ready for evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleSetIR {
    /// The base IRI, for `IRI()` with a relative IRI.
    base: Option<String>,
    /// The prefixes of the rule set, for the output.
    prefixmap: PrefixMap,
    rules: Vec<RuleIR>,
    /// The triples of the `DATA` blocks.
    data: Vec<Triple>,
    dependencies: DependencyGraph,
    strata: Vec<Stratum>,
}

impl RuleSetIR {
    /// Checks the well-formedness conditions of the rule set.
    pub fn check_well_formed(rule_set: &RuleSet) -> Result<(), CompileError> {
        check_rule_set(rule_set)
    }

    /// Compiles a rule set: checks it, builds the dependency graph and
    /// stratifies the rules.
    ///
    /// `IMPORTS` is not supported, so a rule set with imports is an error.
    pub fn compile(rule_set: &RuleSet) -> Result<RuleSetIR, CompileError> {
        if let Some(iri) = rule_set.imports.first() {
            return Err(CompileError::ImportsNotSupported { iri: iri.clone() });
        }
        check_rule_set(rule_set)?;
        let rules: Vec<RuleIR> = rule_set
            .rules
            .iter()
            .enumerate()
            .map(|(n, r)| compile_rule(r, rule_label(r, n)))
            .collect();
        let data = rule_set
            .data
            .iter()
            .flat_map(|d| d.triples.iter())
            .map(|t| Triple::new(data_term(&t.subject), data_term(&t.predicate), data_term(&t.object)))
            .collect();
        let dependencies = DependencyGraph::build(&rules);
        let stratum_of = dependencies.strata(rules.len())?;
        let num_strata = stratum_of.iter().max().map_or(0, |m| m + 1);
        let mut strata = vec![Stratum::default(); num_strata];
        for (n, s) in stratum_of.into_iter().enumerate() {
            if rules[n].run_once {
                strata[s].once.push(n);
            } else {
                strata[s].general.push(n);
            }
        }
        Ok(RuleSetIR {
            base: rule_set.base.clone(),
            prefixmap: rule_set.prefixmap.clone(),
            rules,
            data,
            dependencies,
            strata,
        })
    }

    pub fn base(&self) -> Option<&str> {
        self.base.as_deref()
    }

    /// The prefixes that the rule set declares.
    pub fn prefixmap(&self) -> &PrefixMap {
        &self.prefixmap
    }

    pub fn rules(&self) -> &[RuleIR] {
        &self.rules
    }

    pub fn data(&self) -> &[Triple] {
        &self.data
    }

    pub fn dependencies(&self) -> &DependencyGraph {
        &self.dependencies
    }

    pub fn strata(&self) -> &[Stratum] {
        &self.strata
    }
}

/// A term of a `DATA` block, which has no variables.
fn data_term(t: &TermPattern) -> Term {
    match t {
        TermPattern::BlankNode(b) => Term::BlankNode(b.clone()),
        TermPattern::Triple(t) => Term::from(Triple::new(
            data_term(&t.subject),
            data_term(&t.predicate),
            data_term(&t.object),
        )),
        other => other
            .as_ground_term()
            .unwrap_or_else(|| unreachable!("variables in DATA")),
    }
}

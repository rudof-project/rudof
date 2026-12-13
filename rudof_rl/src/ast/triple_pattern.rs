use crate::term::{Literal, Term, Triple};
use std::collections::BTreeSet;
use std::fmt;

/// A variable, without its `?` or `$`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Var(String);

impl Var {
    pub fn new(name: impl Into<String>) -> Self {
        Var(name.into())
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Var {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "?{}", self.0)
    }
}

/// A position in a triple pattern or a triple template.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TermPattern {
    Var(Var),
    Iri(String),
    /// A blank node. In a rule body it acts as a variable. In a rule head
    /// each solution gives it a fresh blank node.
    BlankNode(String),
    Literal(Literal),
    /// A triple term `<<( s p o )>>`.
    Triple(Box<TriplePattern>),
}

impl TermPattern {
    pub fn iri(iri: impl Into<String>) -> Self {
        TermPattern::Iri(iri.into())
    }

    pub fn var(name: impl Into<String>) -> Self {
        TermPattern::Var(Var::new(name))
    }

    /// Adds the variables of this term to `vars`, inside triple terms too.
    pub fn collect_vars(&self, vars: &mut BTreeSet<Var>) {
        match self {
            TermPattern::Var(v) => {
                vars.insert(v.clone());
            },
            TermPattern::Triple(t) => t.collect_vars(vars),
            _ => {},
        }
    }

    /// Adds the blank nodes of this term to `bnodes`, inside triple terms too.
    pub fn collect_blank_nodes(&self, bnodes: &mut BTreeSet<String>) {
        match self {
            TermPattern::BlankNode(b) => {
                bnodes.insert(b.clone());
            },
            TermPattern::Triple(t) => t.collect_blank_nodes(bnodes),
            _ => {},
        }
    }

    /// The RDF term, if this has no variables and no blank nodes.
    pub fn as_ground_term(&self) -> Option<Term> {
        match self {
            TermPattern::Iri(i) => Some(Term::Iri(i.clone())),
            TermPattern::Literal(l) => Some(Term::Literal(l.clone())),
            TermPattern::Triple(t) => Some(Term::from(Triple::new(
                t.subject.as_ground_term()?,
                t.predicate.as_ground_term()?,
                t.object.as_ground_term()?,
            ))),
            TermPattern::Var(_) | TermPattern::BlankNode(_) => None,
        }
    }

    pub fn has_vars(&self) -> bool {
        match self {
            TermPattern::Var(_) => true,
            TermPattern::Triple(t) => t.has_vars(),
            _ => false,
        }
    }

    pub fn has_blank_nodes(&self) -> bool {
        match self {
            TermPattern::BlankNode(_) => true,
            TermPattern::Triple(t) => t.has_blank_nodes(),
            _ => false,
        }
    }
}

impl From<Term> for TermPattern {
    fn from(term: Term) -> Self {
        match term {
            Term::Iri(i) => TermPattern::Iri(i),
            Term::BlankNode(b) => TermPattern::BlankNode(b),
            Term::Literal(l) => TermPattern::Literal(l),
            Term::Triple(t) => TermPattern::Triple(Box::new(TriplePattern::new(
                t.subject.into(),
                t.predicate.into(),
                t.object.into(),
            ))),
        }
    }
}

impl fmt::Display for TermPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TermPattern::Var(v) => write!(f, "{v}"),
            TermPattern::Iri(i) => write!(f, "<{i}>"),
            TermPattern::BlankNode(b) => write!(f, "_:{b}"),
            TermPattern::Literal(l) => write!(f, "{l}"),
            TermPattern::Triple(t) => write!(f, "<<( {} {} {} )>>", t.subject, t.predicate, t.object),
        }
    }
}

/// A triple pattern in a rule body, or a triple template in a rule head or a
/// data block.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TriplePattern {
    pub subject: TermPattern,
    pub predicate: TermPattern,
    pub object: TermPattern,
}

impl TriplePattern {
    pub fn new(subject: TermPattern, predicate: TermPattern, object: TermPattern) -> Self {
        TriplePattern {
            subject,
            predicate,
            object,
        }
    }

    pub fn terms(&self) -> [&TermPattern; 3] {
        [&self.subject, &self.predicate, &self.object]
    }

    pub fn collect_vars(&self, vars: &mut BTreeSet<Var>) {
        self.terms().into_iter().for_each(|t| t.collect_vars(vars));
    }

    pub fn vars(&self) -> BTreeSet<Var> {
        let mut vars = BTreeSet::new();
        self.collect_vars(&mut vars);
        vars
    }

    pub fn collect_blank_nodes(&self, bnodes: &mut BTreeSet<String>) {
        self.terms().into_iter().for_each(|t| t.collect_blank_nodes(bnodes));
    }

    pub fn has_vars(&self) -> bool {
        self.terms().into_iter().any(TermPattern::has_vars)
    }

    pub fn has_blank_nodes(&self) -> bool {
        self.terms().into_iter().any(TermPattern::has_blank_nodes)
    }
}

impl fmt::Display for TriplePattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.subject, self.predicate, self.object)
    }
}

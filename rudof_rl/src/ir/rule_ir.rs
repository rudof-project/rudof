use crate::ast::{AggregateFunction, Expression};
use crate::term::Term;
use std::fmt;

/// The index of a variable in a solution of a rule.
pub type Slot = usize;

/// A position of a triple pattern in the IR. Blank nodes of the body are
/// variables here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PatternTerm {
    Var(Slot),
    Const(Term),
    Triple(Box<TriplePatternIR>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TriplePatternIR {
    pub subject: PatternTerm,
    pub predicate: PatternTerm,
    pub object: PatternTerm,
}

impl TriplePatternIR {
    pub fn terms(&self) -> [&PatternTerm; 3] {
        [&self.subject, &self.predicate, &self.object]
    }
}

/// A position of a triple template of a rule head.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TemplateTerm {
    Var(Slot),
    Const(Term),
    /// A blank node of the head: each solution gives it a fresh blank node.
    /// The number identifies it within the head.
    BlankNode(usize),
    Triple(Box<TripleTemplateIR>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TripleTemplateIR {
    pub subject: TemplateTerm,
    pub predicate: TemplateTerm,
    pub object: TemplateTerm,
}

impl TripleTemplateIR {
    pub fn terms(&self) -> [&TemplateTerm; 3] {
        [&self.subject, &self.predicate, &self.object]
    }
}

/// An aggregation of a group element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregationIR {
    pub var: Slot,
    pub function: AggregateFunction,
    pub distinct: bool,
    /// `None` is `COUNT(*)`.
    pub argument: Option<Slot>,
}

/// A compiled rule element.
#[derive(Debug, Clone, PartialEq)]
pub enum ElementIR {
    Triple(TriplePatternIR),
    Filter(Expression<Slot>),
    Negation {
        ground: bool,
        inner: Vec<ElementIR>,
    },
    Assignment {
        var: Slot,
        expr: Expression<Slot>,
    },
    Group {
        keys: Vec<Slot>,
        pattern: Vec<ElementIR>,
        aggregations: Vec<AggregationIR>,
    },
}

/// A compiled rule.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleIR {
    /// The IRI of the rule or its position, for messages.
    pub label: String,
    pub head: Vec<TripleTemplateIR>,
    pub body: Vec<ElementIR>,
    /// `WHERE GROUND`: the body matches the base graph only.
    pub ground: bool,
    pub run_once: bool,
    /// The names of the slots: variables, and `_:label` for the blank nodes
    /// of the body.
    pub slots: Vec<String>,
    /// The number of distinct blank nodes in the head.
    pub head_blank_nodes: usize,
}

impl fmt::Display for RuleIR {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rule {}", self.label)
    }
}

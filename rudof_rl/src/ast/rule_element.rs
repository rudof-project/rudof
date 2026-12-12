use crate::ast::{Expression, TriplePattern, Var};

/// An element of a rule body, of a negation element body or of a group pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum RuleElement {
    Triple(TriplePattern),
    Filter(Expression<Var>),
    /// `NOT GROUND? { ... }`. The inner elements are triple patterns and filters.
    Negation {
        ground: bool,
        inner: Vec<RuleElement>,
    },
    /// `SET (?var := expression)`.
    Assignment {
        var: Var,
        expr: Expression<Var>,
    },
    /// `GROUP BY keys { pattern } [ aggregations ]`. The pattern has triple
    /// patterns, filters and assignments.
    Group {
        keys: Vec<Var>,
        pattern: Vec<RuleElement>,
        aggregations: Vec<AggregateAssignment>,
    },
}

/// `?var := COUNT(...)` in a group element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateAssignment {
    pub var: Var,
    pub aggregate: Aggregate,
}

/// An aggregation function with its argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aggregate {
    pub function: AggregateFunction,
    pub distinct: bool,
    /// `None` is `COUNT(*)`.
    pub argument: Option<Var>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AggregateFunction {
    Count,
    Min,
    Max,
    Sum,
}

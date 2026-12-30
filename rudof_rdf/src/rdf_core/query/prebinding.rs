//! The pre-binding of variables of SHACL-SPARQL, which is an insertion of values in the algebra.
//!
//! See <https://www.w3.org/TR/shacl12-sparql/#pre-binding>.

use oxrdf::{Term, Variable};
use spargebra::algebra::{AggregateExpression, Expression, GraphPattern, OrderExpression};
use spargebra::term::{GroundTerm, NamedNodePattern};
use spargebra::{Query, SparqlParser};
use std::mem::take;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PrebindingError {
    #[error("Error parsing query: {0}")]
    Query(String),
    #[error("Invalid pre-bound variable {name}: {error}")]
    Variable { name: String, error: String },
    /// SPARQL has no syntax for a given blank node.
    #[error("Cannot pre-bind ${name} to {term}: a query cannot contain a blank node of the data")]
    BlankNode { name: String, term: Box<Term> },
}

/// The text of `query` with the value of each pre-bound variable, for a store that has no other
/// way to pre-bind variables, such as an endpoint.
///
/// # Arguments
///
/// * `query` - A SPARQL query
/// * `bindings` - The name of each pre-bound variable, without `?` or `$`, and its term
pub fn prebind_query(query: &str, bindings: &[(&str, Term)]) -> Result<String, PrebindingError> {
    let mut query = SparqlParser::new()
        .parse_query(query)
        .map_err(|e| PrebindingError::Query(e.to_string()))?;
    let bindings: Vec<_> = bindings
        .iter()
        .map(|(name, term)| Ok((prebound_variable(name)?, term)))
        .collect::<Result<_, _>>()?;
    if let Some((variable, term)) = values_pattern(&bindings).1.first() {
        return Err(PrebindingError::BlankNode {
            name: variable.as_str().to_owned(),
            term: Box::new((*term).clone()),
        });
    }
    insert_values(&mut query, &bindings, |pattern, bindings| GraphPattern::Join {
        left: Box::new(values_pattern(bindings).0),
        right: Box::new(pattern),
    });
    Ok(query.to_string())
}

pub(crate) fn prebound_variable(name: &str) -> Result<Variable, PrebindingError> {
    Variable::new(name).map_err(|e| PrebindingError::Variable {
        name: name.to_owned(),
        error: e.to_string(),
    })
}

/// A `VALUES` clause with one solution, and the bindings with blank nodes, which it cannot have.
pub(crate) fn values_pattern<'a>(bindings: &[Binding<'a>]) -> (GraphPattern, Vec<Binding<'a>>) {
    let mut variables = Vec::new();
    let mut row = Vec::new();
    let mut others = Vec::new();
    for (variable, term) in bindings {
        if let Ok(term) = GroundTerm::try_from((*term).clone()) {
            variables.push(variable.clone());
            row.push(Some(term));
        } else {
            others.push((variable.clone(), *term));
        }
    }
    let bindings = vec![row];
    (GraphPattern::Values { variables, bindings }, others)
}

/// A pre-bound variable and its term.
pub(crate) type Binding<'a> = (Variable, &'a Term);

/// Applies `insert` to each part of `query` that gives values to variables, with the bindings that
/// the part needs.
///
/// The specification inserts all the values in the basic graph patterns, the paths and the graphs
/// with a variable. This function has the same solutions, with two differences:
///
/// - The parser removes the empty basic graph patterns next to other patterns, so the values also go
///   in `VALUES`, `SERVICE` and the subqueries.
/// - If a part of a query does not mention a variable and another part gives its value, the first one
///   does not get it. This makes simpler plans, and some services, such as the labels of Wikidata, do
///   not accept other patterns.
pub(crate) fn insert_values<'a>(
    query: &mut Query,
    bindings: &[Binding<'a>],
    insert: impl Fn(GraphPattern, &[Binding<'a>]) -> GraphPattern,
) {
    let (Query::Select { pattern, .. }
    | Query::Construct { pattern, .. }
    | Query::Describe { pattern, .. }
    | Query::Ask { pattern, .. }) = query;
    let bindings = mentioned(pattern, bindings);
    Inserter { insert }.query(pattern, &bindings);
}

/// The bindings whose variable is in `pattern`, also in a subquery or in a filter.
fn mentioned<'a>(pattern: &GraphPattern, bindings: &[Binding<'a>]) -> Vec<Binding<'a>> {
    // A longer variable or a string can match too, which is safe
    let text = pattern.to_string();
    let is_mentioned = |(variable, _): &&Binding<'a>| text.contains(&variable.to_string());
    bindings.iter().filter(is_mentioned).cloned().collect()
}

struct Inserter<F> {
    insert: F,
}

impl<'a, F: Fn(GraphPattern, &[Binding<'a>]) -> GraphPattern> Inserter<F> {
    /// The pattern of a query or a subquery. Its projection does not change.
    fn query(&self, pattern: &mut GraphPattern, bindings: &[Binding<'a>]) {
        match pattern {
            GraphPattern::Slice { inner, .. } | GraphPattern::Distinct { inner } | GraphPattern::Reduced { inner } => {
                self.query(inner, bindings)
            },
            GraphPattern::Project { inner, .. } => self.pattern(inner, bindings),
            _ => self.pattern(pattern, bindings),
        }
    }

    fn insert(&self, pattern: &mut GraphPattern, bindings: &[Binding<'a>]) {
        if !bindings.is_empty() {
            *pattern = (self.insert)(take(pattern), bindings);
        }
    }

    /// The solutions of `pattern` get all of `bindings`.
    fn pattern(&self, pattern: &mut GraphPattern, bindings: &[Binding<'a>]) {
        // A blank node can be in many of the patterns that the parser makes from a path
        if is_triples_block(pattern) {
            return self.insert(pattern, bindings);
        }
        match pattern {
            GraphPattern::Bgp { .. } | GraphPattern::Path { .. } | GraphPattern::Values { .. } => {
                self.insert(pattern, bindings);
            },
            GraphPattern::Slice { .. }
            | GraphPattern::Distinct { .. }
            | GraphPattern::Reduced { .. }
            | GraphPattern::Project { .. } => {
                let inside = mentioned(pattern, bindings);
                self.query(pattern, &inside);
                self.insert(pattern, bindings);
            },
            GraphPattern::Graph { name, inner } => {
                self.pattern(inner, bindings);
                if matches!(name, NamedNodePattern::Variable(_)) {
                    self.insert(pattern, bindings);
                }
            },
            GraphPattern::Service { inner, .. } => {
                let inside = mentioned(inner, bindings);
                self.pattern(inner, &inside);
                self.insert(pattern, bindings);
            },
            GraphPattern::Join { left, right } | GraphPattern::Lateral { left, right } => {
                let on_the_right = mentioned(right, bindings);
                self.pattern(left, bindings);
                self.pattern(right, &on_the_right);
            },
            GraphPattern::LeftJoin {
                left,
                right,
                expression,
            } => {
                let on_the_right = mentioned(right, bindings);
                self.pattern(left, bindings);
                self.pattern(right, &on_the_right);
                self.expressions(expression, bindings);
            },
            // The variables of the two sides change the solutions of MINUS
            GraphPattern::Union { left, right } | GraphPattern::Minus { left, right } => {
                self.pattern(left, bindings);
                self.pattern(right, bindings);
            },
            GraphPattern::Filter { expr, inner } => {
                self.pattern(inner, bindings);
                self.expression(expr, bindings);
            },
            GraphPattern::Extend { inner, expression, .. } => {
                self.pattern(inner, bindings);
                self.expression(expression, bindings);
            },
            GraphPattern::OrderBy { inner, expression } => {
                self.pattern(inner, bindings);
                for OrderExpression::Asc(expression) | OrderExpression::Desc(expression) in expression {
                    self.expression(expression, bindings);
                }
            },
            GraphPattern::Group { inner, aggregates, .. } => {
                self.pattern(inner, bindings);
                for (_, aggregate) in aggregates {
                    if let AggregateExpression::FunctionCall { expr, .. } = aggregate {
                        self.expression(expr, bindings);
                    }
                }
            },
        }
    }

    fn expressions<'e>(&self, expressions: impl IntoIterator<Item = &'e mut Expression>, bindings: &[Binding<'a>]) {
        for expression in expressions {
            self.expression(expression, bindings);
        }
    }

    /// An expression has patterns in `EXISTS`.
    fn expression(&self, expression: &mut Expression, bindings: &[Binding<'a>]) {
        match expression {
            Expression::NamedNode(_) | Expression::Literal(_) | Expression::Variable(_) | Expression::Bound(_) => {},
            Expression::Exists(pattern) => {
                let inside = mentioned(pattern, bindings);
                self.pattern(pattern, &inside);
            },
            Expression::Or(a, b)
            | Expression::And(a, b)
            | Expression::Equal(a, b)
            | Expression::SameTerm(a, b)
            | Expression::Greater(a, b)
            | Expression::GreaterOrEqual(a, b)
            | Expression::Less(a, b)
            | Expression::LessOrEqual(a, b)
            | Expression::Add(a, b)
            | Expression::Subtract(a, b)
            | Expression::Multiply(a, b)
            | Expression::Divide(a, b) => {
                self.expression(a, bindings);
                self.expression(b, bindings);
            },
            Expression::UnaryPlus(a) | Expression::UnaryMinus(a) | Expression::Not(a) => self.expression(a, bindings),
            Expression::If(a, b, c) => {
                self.expression(a, bindings);
                self.expression(b, bindings);
                self.expression(c, bindings);
            },
            Expression::In(a, list) => {
                self.expression(a, bindings);
                self.expressions(list, bindings);
            },
            Expression::Coalesce(list) | Expression::FunctionCall(_, list) => self.expressions(list, bindings),
        }
    }
}

/// Whether a pattern only has triple patterns and paths.
pub(crate) fn is_triples_block(pattern: &GraphPattern) -> bool {
    match pattern {
        GraphPattern::Bgp { .. } | GraphPattern::Path { .. } => true,
        GraphPattern::Join { left, right } => is_triples_block(left) && is_triples_block(right),
        _ => false,
    }
}

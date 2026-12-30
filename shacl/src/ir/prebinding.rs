//! The restrictions of SHACL-SPARQL on queries with pre-bound variables.
//!
//! See <https://www.w3.org/TR/shacl12-sparql/#pre-binding>.

use spargebra::SparqlParser;
use spargebra::algebra::{AggregateExpression, Expression, GraphPattern, OrderExpression};
use spargebra::term::Variable;
use std::fmt::{Display, Formatter};

/// A part of a query that the definition of pre-binding does not allow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrebindingViolation {
    /// A `MINUS` clause.
    Minus,
    /// A `SERVICE` clause, which only an option forbids.
    Service,
    /// A `VALUES` clause that mentions a pre-bound variable.
    Values(String),
    /// `AS ?var` for a pre-bound variable.
    As(String),
}

impl Display for PrebindingViolation {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            PrebindingViolation::Minus => write!(f, "it contains MINUS"),
            PrebindingViolation::Service => write!(f, "it contains SERVICE"),
            PrebindingViolation::Values(var) => write!(f, "a VALUES clause mentions the pre-bound variable ${var}"),
            PrebindingViolation::As(var) => write!(f, "it uses AS ${var} for the pre-bound variable ${var}"),
        }
    }
}

/// The first part of `query` that the pre-binding of the variables `prebound` does not allow.
///
/// A query that does not parse has no violation here. Running it reports the syntax error.
pub(crate) fn prebinding_violation(query: &str, prebound: &[&str]) -> Option<PrebindingViolation> {
    let prebound: Vec<Variable> = prebound.iter().map(|v| Variable::new_unchecked(*v)).collect();
    let checker = Checker {
        prebound: &prebound,
        only_service: false,
    };
    checker.query(query)
}

/// Whether `query` has a `SERVICE` clause. A query that does not parse has none, and it cannot run.
pub(crate) fn has_service(query: &str) -> bool {
    let checker = Checker {
        prebound: &[],
        only_service: true,
    };
    // $PATH can be a part of a path, where SPARQL does not accept a variable
    checker.query(&query.replace("$PATH", "<urn:x-rudof:path>")).is_some()
}

struct Checker<'a> {
    prebound: &'a [Variable],
    /// Looks for `SERVICE`, and not for the violations of pre-binding.
    only_service: bool,
}

impl Checker<'_> {
    fn query(&self, query: &str) -> Option<PrebindingViolation> {
        let query = SparqlParser::new().parse_query(query).ok()?;
        match &query {
            spargebra::Query::Select { pattern, .. }
            | spargebra::Query::Construct { pattern, .. }
            | spargebra::Query::Describe { pattern, .. }
            | spargebra::Query::Ask { pattern, .. } => self.pattern(pattern),
        }
    }

    fn prebound(&self, variable: &Variable) -> Option<String> {
        self.prebound.contains(variable).then(|| variable.as_str().to_owned())
    }

    fn pattern(&self, pattern: &GraphPattern) -> Option<PrebindingViolation> {
        match pattern {
            GraphPattern::Bgp { .. } | GraphPattern::Path { .. } => None,
            GraphPattern::Minus { .. } if !self.only_service => Some(PrebindingViolation::Minus),
            GraphPattern::Service { .. } if self.only_service => Some(PrebindingViolation::Service),
            GraphPattern::Values { variables, .. } => variables
                .iter()
                .find_map(|v| self.prebound(v))
                .map(PrebindingViolation::Values),
            GraphPattern::Extend {
                inner,
                variable,
                expression,
            } => self
                .prebound(variable)
                .map(PrebindingViolation::As)
                .or_else(|| self.expression(expression))
                .or_else(|| self.pattern(inner)),
            GraphPattern::Join { left, right }
            | GraphPattern::Union { left, right }
            | GraphPattern::Minus { left, right }
            | GraphPattern::Lateral { left, right } => self.pattern(left).or_else(|| self.pattern(right)),
            GraphPattern::LeftJoin {
                left,
                right,
                expression,
            } => self
                .pattern(left)
                .or_else(|| self.pattern(right))
                .or_else(|| expression.as_ref().and_then(|e| self.expression(e))),
            GraphPattern::Filter { expr, inner } => self.expression(expr).or_else(|| self.pattern(inner)),
            GraphPattern::OrderBy { inner, expression } => expression
                .iter()
                .find_map(|e| match e {
                    OrderExpression::Asc(e) | OrderExpression::Desc(e) => self.expression(e),
                })
                .or_else(|| self.pattern(inner)),
            GraphPattern::Group { inner, aggregates, .. } => aggregates
                .iter()
                .find_map(|(variable, aggregate)| {
                    self.prebound(variable)
                        .map(PrebindingViolation::As)
                        .or_else(|| match aggregate {
                            AggregateExpression::CountSolutions { .. } => None,
                            AggregateExpression::FunctionCall { expr, .. } => self.expression(expr),
                        })
                })
                .or_else(|| self.pattern(inner)),
            GraphPattern::Graph { inner, .. }
            | GraphPattern::Service { inner, .. }
            | GraphPattern::Project { inner, .. }
            | GraphPattern::Distinct { inner }
            | GraphPattern::Reduced { inner }
            | GraphPattern::Slice { inner, .. } => self.pattern(inner),
        }
    }

    fn expression(&self, expression: &Expression) -> Option<PrebindingViolation> {
        match expression {
            Expression::NamedNode(_) | Expression::Literal(_) | Expression::Variable(_) | Expression::Bound(_) => None,
            Expression::Exists(pattern) => self.pattern(pattern),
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
            | Expression::Divide(a, b) => self.expression(a).or_else(|| self.expression(b)),
            Expression::UnaryPlus(a) | Expression::UnaryMinus(a) | Expression::Not(a) => self.expression(a),
            Expression::If(a, b, c) => self
                .expression(a)
                .or_else(|| self.expression(b))
                .or_else(|| self.expression(c)),
            Expression::In(a, list) => self
                .expression(a)
                .or_else(|| list.iter().find_map(|e| self.expression(e))),
            Expression::Coalesce(list) | Expression::FunctionCall(_, list) => {
                list.iter().find_map(|e| self.expression(e))
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn violation(query: &str) -> Option<PrebindingViolation> {
        prebinding_violation(query, &["this"])
    }

    #[test]
    fn allowed_queries() {
        assert_eq!(violation("SELECT $this WHERE { $this ?p ?o }"), None);
        assert_eq!(violation("SELECT $this ?v WHERE { VALUES ?v { 1 } $this ?p ?v }"), None);
        assert_eq!(violation("SELECT $this WHERE { BIND ($this AS ?that) }"), None);
        assert_eq!(
            violation("SELECT $this WHERE { { SELECT ?x WHERE { ?x ?p ?o } } }"),
            None
        );
        assert_eq!(violation("not a query"), None);
    }

    #[test]
    fn service() {
        assert!(has_service(
            "SELECT * WHERE { SERVICE <http://example.org/> { ?s ?p ?o } }"
        ));
        assert!(has_service("ASK { ?s ?p ?o MINUS { SERVICE SILENT ?s { ?s ?p ?o } } }"));
        assert!(!has_service(
            "ASK { ?s ?p 'SERVICE <http://example.org/> { }' MINUS { ?s ?p 1 } }"
        ));
    }

    #[test]
    fn minus() {
        assert_eq!(
            violation("SELECT $this WHERE { $this ?p ?o MINUS { $this ?p 1 } }"),
            Some(PrebindingViolation::Minus)
        );
        assert_eq!(
            violation("SELECT $this WHERE { FILTER NOT EXISTS { ?s ?p ?o MINUS { ?s ?p 1 } } }"),
            Some(PrebindingViolation::Minus)
        );
    }

    #[test]
    fn values_of_a_prebound_variable() {
        assert_eq!(
            violation("SELECT $this WHERE { VALUES $this { <http://example.org/a> } }"),
            Some(PrebindingViolation::Values("this".to_owned()))
        );
    }

    #[test]
    fn as_a_prebound_variable() {
        assert_eq!(
            violation("SELECT $this WHERE { BIND (true AS $this) }"),
            Some(PrebindingViolation::As("this".to_owned()))
        );
        assert_eq!(
            violation("SELECT (1 AS ?this) WHERE { }"),
            Some(PrebindingViolation::As("this".to_owned()))
        );
        assert_eq!(
            violation("SELECT ?this WHERE { { SELECT (COUNT(*) AS ?this) WHERE { ?s ?p ?o } } }"),
            Some(PrebindingViolation::As("this".to_owned()))
        );
    }
}

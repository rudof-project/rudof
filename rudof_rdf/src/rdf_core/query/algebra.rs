//! A visit to all the parts of the algebra of a query.

use spargebra::Query;
use spargebra::algebra::{AggregateExpression, Expression, GraphPattern, OrderExpression};

/// Changes the parts of a query. The visit gives a part after the parts inside it. It does not go in
/// `SERVICE`, because another service evaluates its pattern.
pub(crate) trait AlgebraVisitor {
    /// Whether to visit the parts of `pattern`.
    fn enters(&self, _pattern: &GraphPattern) -> bool {
        true
    }

    fn pattern(&mut self, _pattern: &mut GraphPattern) {}

    fn expression(&mut self, _expression: &mut Expression) {}
}

pub(crate) fn visit(query: &mut Query, visitor: &mut impl AlgebraVisitor) {
    let (Query::Select { pattern, .. }
    | Query::Construct { pattern, .. }
    | Query::Describe { pattern, .. }
    | Query::Ask { pattern, .. }) = query;
    visit_pattern(pattern, visitor);
}

fn visit_pattern(pattern: &mut GraphPattern, visitor: &mut impl AlgebraVisitor) {
    if matches!(pattern, GraphPattern::Service { .. }) || !visitor.enters(pattern) {
        return;
    }
    match pattern {
        GraphPattern::Bgp { .. }
        | GraphPattern::Path { .. }
        | GraphPattern::Values { .. }
        | GraphPattern::Service { .. } => {},
        GraphPattern::Join { left, right }
        | GraphPattern::Lateral { left, right }
        | GraphPattern::Union { left, right }
        | GraphPattern::Minus { left, right } => {
            visit_pattern(left, visitor);
            visit_pattern(right, visitor);
        },
        GraphPattern::LeftJoin {
            left,
            right,
            expression,
        } => {
            visit_pattern(left, visitor);
            visit_pattern(right, visitor);
            visit_expressions(expression, visitor);
        },
        GraphPattern::Filter { expr, inner } => {
            visit_pattern(inner, visitor);
            visit_expression(expr, visitor);
        },
        GraphPattern::Extend { inner, expression, .. } => {
            visit_pattern(inner, visitor);
            visit_expression(expression, visitor);
        },
        GraphPattern::OrderBy { inner, expression } => {
            visit_pattern(inner, visitor);
            for OrderExpression::Asc(expression) | OrderExpression::Desc(expression) in expression {
                visit_expression(expression, visitor);
            }
        },
        GraphPattern::Group { inner, aggregates, .. } => {
            visit_pattern(inner, visitor);
            for (_, aggregate) in aggregates {
                if let AggregateExpression::FunctionCall { expr, .. } = aggregate {
                    visit_expression(expr, visitor);
                }
            }
        },
        GraphPattern::Graph { inner, .. }
        | GraphPattern::Project { inner, .. }
        | GraphPattern::Distinct { inner }
        | GraphPattern::Reduced { inner }
        | GraphPattern::Slice { inner, .. } => visit_pattern(inner, visitor),
    }
    visitor.pattern(pattern);
}

fn visit_expressions<'e>(expressions: impl IntoIterator<Item = &'e mut Expression>, visitor: &mut impl AlgebraVisitor) {
    for expression in expressions {
        visit_expression(expression, visitor);
    }
}

fn visit_expression(expression: &mut Expression, visitor: &mut impl AlgebraVisitor) {
    match expression {
        Expression::NamedNode(_) | Expression::Literal(_) | Expression::Variable(_) | Expression::Bound(_) => {},
        Expression::Exists(pattern) => visit_pattern(pattern, visitor),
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
            visit_expression(a, visitor);
            visit_expression(b, visitor);
        },
        Expression::UnaryPlus(a) | Expression::UnaryMinus(a) | Expression::Not(a) => visit_expression(a, visitor),
        Expression::If(a, b, c) => {
            visit_expression(a, visitor);
            visit_expression(b, visitor);
            visit_expression(c, visitor);
        },
        Expression::In(a, list) => {
            visit_expression(a, visitor);
            visit_expressions(list, visitor);
        },
        Expression::Coalesce(list) | Expression::FunctionCall(_, list) => visit_expressions(list, visitor),
    }
    visitor.expression(expression);
}

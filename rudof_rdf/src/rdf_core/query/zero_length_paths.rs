//! The paths of length zero of a term that is not in the graph.

use crate::rdf_core::query::algebra::{AlgebraVisitor, visit};
use spargebra::Query;
use spargebra::algebra::{Expression, GraphPattern, PropertyPathExpression};
use spargebra::term::{GroundTerm, NamedNodePattern, TermPattern};
use std::mem::take;

/// Adds the solutions that the engine does not find for the paths `p*` and `p?`.
///
/// In SPARQL, `:a p* ?x` and `?x p* :a` always have the solution `?x = :a`. The engine only gives it
/// if `:a` is a subject or an object in the graph.
///
/// See <https://www.w3.org/TR/sparql11-query/#defn_evalPathZeroLengthPath>.
pub fn add_zero_length_paths(query: &mut Query) {
    visit(query, &mut ZeroLengthPaths);
}

struct ZeroLengthPaths;

impl AlgebraVisitor for ZeroLengthPaths {
    /// A term can be in only some of the graphs of a variable, which `VALUES` does not bind.
    fn enters(&self, pattern: &GraphPattern) -> bool {
        let GraphPattern::Graph { name, .. } = pattern else {
            return true;
        };
        !matches!(name, NamedNodePattern::Variable(_))
    }

    fn pattern(&mut self, pattern: &mut GraphPattern) {
        let GraphPattern::Path {
            subject,
            path: PropertyPathExpression::ZeroOrMore(_) | PropertyPathExpression::ZeroOrOne(_),
            object,
        } = pattern
        else {
            return;
        };
        let (term, variable) = match (&*subject, &*object) {
            (term, TermPattern::Variable(variable)) | (TermPattern::Variable(variable), term) => (term, variable),
            (subject, object) => {
                if ground(subject).is_some() && subject == object {
                    // One solution without variables
                    *pattern = GraphPattern::default();
                }
                return;
            },
        };
        let Some((term, constant)) = ground(term) else {
            return;
        };
        let variable = variable.clone();
        let same = Expression::SameTerm(Box::new(variable.clone().into()), Box::new(constant));
        *pattern = GraphPattern::Union {
            left: Box::new(GraphPattern::Values {
                variables: vec![variable],
                bindings: vec![vec![Some(term)]],
            }),
            right: Box::new(GraphPattern::Filter {
                expr: Expression::Not(Box::new(same)),
                inner: Box::new(take(pattern)),
            }),
        };
    }
}

/// An IRI or a literal, as a value and as an expression.
fn ground(term: &TermPattern) -> Option<(GroundTerm, Expression)> {
    match term {
        TermPattern::NamedNode(iri) => Some((iri.clone().into(), iri.clone().into())),
        TermPattern::Literal(literal) => Some((literal.clone().into(), literal.clone().into())),
        _ => None,
    }
}

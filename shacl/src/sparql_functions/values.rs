//! The values of RDF terms that the functions need.

use crate::error::IRError;
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, NumericLiteral};

pub(super) fn boolean<Rdf: NeighsRDF>(value: bool) -> Rdf::Term {
    Rdf::object_as_term(&Object::Literal(ConcreteLiteral::BooleanLiteral(value)))
}

pub(super) fn as_literal<Rdf: NeighsRDF>(term: &Rdf::Term) -> Option<ConcreteLiteral> {
    match Rdf::term_as_object(term) {
        // An ill-typed literal stays as it is
        Ok(Object::Literal(literal)) => Some(literal.clone().into_checked_literal().unwrap_or(literal)),
        _ => None,
    }
}

pub(super) fn as_integer<Rdf: NeighsRDF>(term: &Rdf::Term) -> Option<i128> {
    match as_literal::<Rdf>(term)?.numeric_value() {
        Some(NumericLiteral::Integer(n)) => Some(n),
        _ => None,
    }
}

/// Language tags are case-insensitive, and an [`Object`] has a normalized tag.
pub(super) fn is_same_term<Rdf: NeighsRDF>(a: &Rdf::Term, b: &Rdf::Term) -> Result<bool, IRError> {
    if a == b {
        return Ok(true);
    }
    let has_lang = as_literal::<Rdf>(a).is_some_and(|literal| literal.lang().is_some());
    Ok(has_lang && Rdf::term_as_object(a)? == Rdf::term_as_object(b)?)
}

/// https://www.w3.org/TR/sparql12-query/#ebv
pub(super) fn effective_boolean_value<Rdf: NeighsRDF>(term: &Rdf::Term) -> Option<bool> {
    let literal = as_literal::<Rdf>(term)?;
    match &literal {
        ConcreteLiteral::BooleanLiteral(value) => Some(*value),
        ConcreteLiteral::StringLiteral { lexical_form, lang, .. } => lang.is_none().then_some(!lexical_form.is_empty()),
        ConcreteLiteral::NumericLiteral(number) => Some(match number {
            NumericLiteral::Double(d) => *d != 0.0 && !d.is_nan(),
            NumericLiteral::Float(d) => *d != 0.0 && !d.is_nan(),
            other => other.to_decimal().is_none_or(|d| !d.is_zero()),
        }),
        _ => None,
    }
}

pub(super) fn is_nan<Rdf: NeighsRDF>(term: &Rdf::Term) -> bool {
    match as_literal::<Rdf>(term) {
        Some(ConcreteLiteral::NumericLiteral(NumericLiteral::Double(d))) => d.is_nan(),
        Some(ConcreteLiteral::NumericLiteral(NumericLiteral::Float(d))) => d.is_nan(),
        _ => false,
    }
}

pub(super) fn string<Rdf: NeighsRDF>(text: &str) -> Rdf::Term {
    Rdf::object_as_term(&Object::Literal(ConcreteLiteral::str(text)))
}

use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::{Object, literal::ConcreteLiteral};
use serde::{Deserialize, Serialize};
use std::fmt::Display;

#[derive(PartialEq, Eq, Clone, Hash, Debug, Serialize, Deserialize)]
pub enum ObjectValue {
    IriRef(IriS),
    ObjectLiteral(ConcreteLiteral),
    TripleTerm(Box<Object>),
}

impl ObjectValue {
    pub(crate) fn match_value(&self, object: &Object) -> bool {
        match self {
            ObjectValue::IriRef(iri_expected) => match object {
                Object::Iri(iri) => iri == iri_expected,
                _ => false,
            },
            ObjectValue::ObjectLiteral(literal_expected) => match object {
                Object::Literal(lit) => lit.match_literal(literal_expected),
                _ => false,
            },
            ObjectValue::TripleTerm(expected) => same_term(expected, object),
        }
    }

    pub fn show_qualified(&self, prefixmap: &PrefixMap) -> String {
        match self {
            ObjectValue::IriRef(iri) => prefixmap.qualify(iri),
            ObjectValue::ObjectLiteral(lit) => lit.to_string(),
            ObjectValue::TripleTerm(term) => term.show_qualified(prefixmap),
        }
    }
}

/// Whether the two terms are equal. Literals are compared like the ones that are not in a triple
/// term.
fn same_term(expected: &Object, object: &Object) -> bool {
    match (expected, object) {
        (Object::Literal(expected), Object::Literal(lit)) => lit.match_literal(expected),
        (
            Object::Triple {
                subject: expected_subject,
                predicate: expected_predicate,
                object: expected_object,
            },
            Object::Triple {
                subject,
                predicate,
                object,
            },
        ) => expected_subject == subject && expected_predicate == predicate && same_term(expected_object, object),
        _ => expected == object,
    }
}

impl Display for ObjectValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObjectValue::IriRef(iri) => {
                write!(f, "{iri}")?;
                Ok(())
            },
            ObjectValue::ObjectLiteral(lit) => {
                write!(f, "{lit}")
            },
            ObjectValue::TripleTerm(term) => write!(f, "{term}"),
        }
    }
}

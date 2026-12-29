//! The functions about RDF terms, which do not need a SPARQL engine.

use crate::error::IRError;
use crate::ir::node_expr::node_as_object;
use crate::sparql_functions::SparqlFunction;
use crate::sparql_functions::values::{
    as_integer, as_literal, boolean, effective_boolean_value, is_nan, is_same_term, string,
};
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object, Term};

pub(super) enum Native<T> {
    Value(T),
    /// The function has no value for these arguments.
    Error,
    /// Only a SPARQL engine knows the value.
    Unknown,
}

impl<T> From<Option<T>> for Native<T> {
    fn from(value: Option<T>) -> Self {
        value.map_or(Native::Error, Native::Value)
    }
}

/// Applies a function to the values of all its arguments.
pub(super) fn apply<Rdf: NeighsRDF>(
    function: SparqlFunction,
    arguments: &[Rdf::Term],
) -> Result<Native<Rdf::Term>, IRError> {
    use SparqlFunction as F;

    let value = match (function, arguments) {
        (F::IsIri | F::IsUri, [term]) => Some(boolean::<Rdf>(term.is_iri())),
        (F::IsBlank, [term]) => Some(boolean::<Rdf>(term.is_blank_node())),
        (F::IsLiteral, [term]) => Some(boolean::<Rdf>(term.is_literal())),
        (F::IsTriple, [term]) => Some(boolean::<Rdf>(term.is_triple())),
        (F::SameTerm, [a, b]) => Some(boolean::<Rdf>(is_same_term::<Rdf>(a, b)?)),
        // The only difference with `=`
        (F::SameValue, [a, b]) if is_nan::<Rdf>(a) && is_nan::<Rdf>(b) => Some(boolean::<Rdf>(true)),
        (F::LogicalNot, [value]) => effective_boolean_value::<Rdf>(value).map(|value| boolean::<Rdf>(!value)),
        (F::Subject, [term]) => part::<Rdf>(term, |subject, _, _| node_as_object(subject))?,
        (F::Predicate, [term]) => part::<Rdf>(term, |_, predicate, _| Object::Iri(predicate))?,
        (F::Object, [term]) => part::<Rdf>(term, |_, _, object| object)?,
        (F::Triple, [subject, predicate, object]) => triple::<Rdf>(subject, predicate, object)?,
        (F::Lang, [term]) => as_literal::<Rdf>(term).map(|literal| {
            let lang = literal.lang().map(|lang| lang.to_string());
            string::<Rdf>(&lang.unwrap_or_default())
        }),
        (F::LangDir, [term]) => as_literal::<Rdf>(term).map(|literal| {
            let direction = literal.direction().map(|direction| direction.to_string());
            string::<Rdf>(&direction.unwrap_or_default())
        }),
        (F::HasLang, [term]) => {
            let literal = as_literal::<Rdf>(term);
            Some(boolean::<Rdf>(literal.is_some_and(|literal| literal.lang().is_some())))
        },
        (F::HasLangDir, [term]) => {
            let literal = as_literal::<Rdf>(term);
            Some(boolean::<Rdf>(
                literal.is_some_and(|literal| literal.direction().is_some()),
            ))
        },
        (_, [a, b]) => {
            // The counts of node expressions are integers
            let (Some(a), Some(b)) = (as_integer::<Rdf>(a), as_integer::<Rdf>(b)) else {
                return Ok(Native::Unknown);
            };
            Some(boolean::<Rdf>(match function {
                F::Equals | F::SameValue => a == b,
                F::NotEquals => a != b,
                F::LessThan => a < b,
                F::LessThanOrEqual => a <= b,
                F::GreaterThan => a > b,
                F::GreaterThanOrEqual => a >= b,
                _ => return Ok(Native::Unknown),
            }))
        },
        _ => return Ok(Native::Unknown),
    };
    Ok(value.into())
}

fn part<Rdf: NeighsRDF>(
    term: &Rdf::Term,
    select: fn(IriOrBlankNode, rudof_iri::IriS, Object) -> Object,
) -> Result<Option<Rdf::Term>, IRError> {
    Ok(match Rdf::term_as_object(term)? {
        Object::Triple {
            subject,
            predicate,
            object,
        } => Some(Rdf::object_as_term(&select(*subject, predicate, *object))),
        _ => None,
    })
}

/// The triple term, if each part can be in its position.
fn triple<Rdf: NeighsRDF>(
    subject: &Rdf::Term,
    predicate: &Rdf::Term,
    object: &Rdf::Term,
) -> Result<Option<Rdf::Term>, IRError> {
    let subject = match Rdf::term_as_object(subject)? {
        Object::Iri(iri) => IriOrBlankNode::Iri(iri),
        Object::BlankNode(id) => IriOrBlankNode::BlankNode(id),
        Object::Literal(_) | Object::Triple { .. } => return Ok(None),
    };
    let Object::Iri(predicate) = Rdf::term_as_object(predicate)? else {
        return Ok(None);
    };
    Ok(Some(Rdf::object_as_term(&Object::Triple {
        subject: Box::new(subject),
        predicate,
        object: Box::new(Rdf::term_as_object(object)?),
    })))
}

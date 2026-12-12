//! RDF terms as SPARQL-RL sees them.
//!
//! Inference must reproduce the exact terms of the data, so a literal keeps
//! its lexical form: `"01"^^xsd:integer` and `"1"^^xsd:integer` are different
//! terms.

use crate::vocab::{RDF_DIR_LANG_STRING, RDF_LANG_STRING, XSD_STRING};
use prefixmap::IriRef;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::{BaseDirection, ConcreteLiteral, Lang};
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object};
use std::fmt;

/// The base direction of a directional language-tagged string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Direction {
    Ltr,
    Rtl,
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Direction::Ltr => write!(f, "ltr"),
            Direction::Rtl => write!(f, "rtl"),
        }
    }
}

/// An RDF literal.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Literal {
    lexical_form: String,
    datatype: String,
    language: Option<String>,
    direction: Option<Direction>,
}

impl Literal {
    /// A simple literal, with datatype `xsd:string`.
    pub fn string(lexical_form: impl Into<String>) -> Self {
        Literal {
            lexical_form: lexical_form.into(),
            datatype: XSD_STRING.to_owned(),
            language: None,
            direction: None,
        }
    }

    pub fn typed(lexical_form: impl Into<String>, datatype: impl Into<String>) -> Self {
        let datatype = datatype.into();
        if datatype == XSD_STRING {
            return Literal::string(lexical_form);
        }
        Literal {
            lexical_form: lexical_form.into(),
            datatype,
            language: None,
            direction: None,
        }
    }

    /// A language-tagged string. Language tags are case-insensitive, so they
    /// are kept in lower case.
    pub fn lang_string(lexical_form: impl Into<String>, language: &str, direction: Option<Direction>) -> Self {
        Literal {
            lexical_form: lexical_form.into(),
            datatype: if direction.is_some() {
                RDF_DIR_LANG_STRING
            } else {
                RDF_LANG_STRING
            }
            .to_owned(),
            language: Some(language.to_ascii_lowercase()),
            direction,
        }
    }

    pub fn lexical_form(&self) -> &str {
        &self.lexical_form
    }

    pub fn datatype(&self) -> &str {
        &self.datatype
    }

    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }

    pub fn is_simple(&self) -> bool {
        self.datatype == XSD_STRING
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"")?;
        for c in self.lexical_form.chars() {
            match c {
                '"' => write!(f, "\\\"")?,
                '\\' => write!(f, "\\\\")?,
                '\n' => write!(f, "\\n")?,
                '\r' => write!(f, "\\r")?,
                c => write!(f, "{c}")?,
            }
        }
        write!(f, "\"")?;
        match (&self.language, &self.direction) {
            (Some(lang), Some(dir)) => write!(f, "@{lang}--{dir}"),
            (Some(lang), None) => write!(f, "@{lang}"),
            _ if self.is_simple() => Ok(()),
            _ => write!(f, "^^<{}>", self.datatype),
        }
    }
}

/// An RDF term: an IRI, a blank node, a literal or a triple term.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Term {
    Iri(String),
    BlankNode(String),
    Literal(Literal),
    Triple(Box<Triple>),
}

impl Term {
    pub fn iri(iri: impl Into<String>) -> Self {
        Term::Iri(iri.into())
    }

    pub fn is_iri(&self) -> bool {
        matches!(self, Term::Iri(_))
    }

    pub fn is_blank_node(&self) -> bool {
        matches!(self, Term::BlankNode(_))
    }

    pub fn is_literal(&self) -> bool {
        matches!(self, Term::Literal(_))
    }

    pub fn is_triple(&self) -> bool {
        matches!(self, Term::Triple(_))
    }

    /// An IRI or a blank node, the terms RDF 1.2 allows as the subject of a triple.
    pub fn is_subject(&self) -> bool {
        matches!(self, Term::Iri(_) | Term::BlankNode(_))
    }

    pub fn as_literal(&self) -> Option<&Literal> {
        match self {
            Term::Literal(l) => Some(l),
            _ => None,
        }
    }

    pub fn as_iri(&self) -> Option<&str> {
        match self {
            Term::Iri(i) => Some(i),
            _ => None,
        }
    }

    pub fn as_triple(&self) -> Option<&Triple> {
        match self {
            Term::Triple(t) => Some(t),
            _ => None,
        }
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Iri(iri) => write!(f, "<{iri}>"),
            Term::BlankNode(id) => write!(f, "_:{id}"),
            Term::Literal(l) => write!(f, "{l}"),
            Term::Triple(t) => write!(f, "<<( {} {} {} )>>", t.subject, t.predicate, t.object),
        }
    }
}

impl From<Literal> for Term {
    fn from(l: Literal) -> Self {
        Term::Literal(l)
    }
}

impl From<Triple> for Term {
    fn from(t: Triple) -> Self {
        Term::Triple(Box::new(t))
    }
}

/// An RDF triple. Inferred triples are always well formed: the subject is an
/// IRI or a blank node and the predicate is an IRI.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Triple {
    pub subject: Term,
    pub predicate: Term,
    pub object: Term,
}

impl Triple {
    pub fn new(subject: Term, predicate: Term, object: Term) -> Self {
        Triple {
            subject,
            predicate,
            object,
        }
    }

    /// Whether the triple is a valid RDF triple.
    pub fn is_valid(&self) -> bool {
        self.subject.is_subject() && self.predicate.is_iri() && valid_object(&self.object)
    }
}

fn valid_object(term: &Term) -> bool {
    match term {
        Term::Triple(t) => t.is_valid(),
        _ => true,
    }
}

impl fmt::Display for Triple {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {} .", self.subject, self.predicate, self.object)
    }
}

// Conversions to and from the rudof_rdf term model.

impl From<&Literal> for ConcreteLiteral {
    fn from(l: &Literal) -> Self {
        match (&l.language, l.direction) {
            (Some(lang), dir) => match Lang::new(lang.as_str()) {
                Ok(lang) => match dir {
                    Some(Direction::Ltr) => ConcreteLiteral::dir_lang_str(&l.lexical_form, lang, BaseDirection::Ltr),
                    Some(Direction::Rtl) => ConcreteLiteral::dir_lang_str(&l.lexical_form, lang, BaseDirection::Rtl),
                    None => ConcreteLiteral::lang_str(&l.lexical_form, lang),
                },
                // The parser only accepts valid tags, so this keeps the text at least.
                Err(_) => ConcreteLiteral::str(&l.lexical_form),
            },
            (None, _) if l.is_simple() => ConcreteLiteral::str(&l.lexical_form),
            (None, _) => ConcreteLiteral::DatatypeLiteral {
                lexical_form: l.lexical_form.clone(),
                datatype: IriRef::iri(IriS::new_unchecked(&l.datatype)),
            },
        }
    }
}

impl From<&ConcreteLiteral> for Literal {
    fn from(l: &ConcreteLiteral) -> Self {
        match l {
            ConcreteLiteral::StringLiteral {
                lexical_form,
                lang: Some(lang),
                direction,
            } => Literal::lang_string(
                lexical_form.clone(),
                &lang.to_string(),
                direction.map(|d| match d {
                    BaseDirection::Ltr => Direction::Ltr,
                    BaseDirection::Rtl => Direction::Rtl,
                }),
            ),
            ConcreteLiteral::StringLiteral {
                lexical_form,
                lang: None,
                ..
            } => Literal::string(lexical_form.clone()),
            other => {
                let datatype = other.datatype();
                let datatype = datatype.get_iri().map(|i| i.as_str().to_owned()).unwrap_or_default();
                Literal::typed(other.lexical_form(), datatype)
            },
        }
    }
}

impl From<&Term> for Object {
    fn from(term: &Term) -> Self {
        match term {
            Term::Iri(iri) => Object::Iri(IriS::new_unchecked(iri)),
            Term::BlankNode(id) => Object::BlankNode(id.clone()),
            Term::Literal(l) => Object::Literal(l.into()),
            Term::Triple(t) => Object::Triple {
                subject: Box::new(match &t.subject {
                    Term::BlankNode(id) => IriOrBlankNode::BlankNode(id.clone()),
                    other => IriOrBlankNode::Iri(IriS::new_unchecked(other.as_iri().unwrap_or_default())),
                }),
                predicate: IriS::new_unchecked(t.predicate.as_iri().unwrap_or_default()),
                object: Box::new((&t.object).into()),
            },
        }
    }
}

impl From<&Object> for Term {
    fn from(object: &Object) -> Self {
        match object {
            Object::Iri(iri) => Term::Iri(iri.as_str().to_owned()),
            Object::BlankNode(id) => Term::BlankNode(id.clone()),
            Object::Literal(l) => Term::Literal(l.into()),
            Object::Triple {
                subject,
                predicate,
                object,
            } => Term::Triple(Box::new(Triple::new(
                match subject.as_ref() {
                    IriOrBlankNode::BlankNode(id) => Term::BlankNode(id.clone()),
                    IriOrBlankNode::Iri(iri) => Term::Iri(iri.as_str().to_owned()),
                },
                Term::Iri(predicate.as_str().to_owned()),
                object.as_ref().into(),
            ))),
        }
    }
}

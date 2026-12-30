use prefixmap::IriRef;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum Value {
    Iri(IriRef),
    Literal(ConcreteLiteral),
    /// The label of the blank node, without `_:`.
    BlankNode(String),
    /// Always an [`Object::Triple`].
    TripleTerm(Object),
}

impl From<IriS> for Value {
    fn from(value: IriS) -> Self {
        Value::Iri(IriRef::iri(value))
    }
}

impl From<ConcreteLiteral> for Value {
    fn from(value: ConcreteLiteral) -> Self {
        Value::Literal(value)
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Iri(iri) => write!(f, "value({iri})"),
            Value::Literal(lit) => write!(f, "literal({lit})"),
            Value::BlankNode(label) => write!(f, "blankNode(_:{label})"),
            Value::TripleTerm(triple) => write!(f, "tripleTerm({triple})"),
        }
    }
}

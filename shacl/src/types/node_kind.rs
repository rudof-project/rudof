use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum NodeKind {
    Iri,
    Lit,
    BNode,
    BNodeOrIri,
    BNodeOrLit,
    IriOrLit,
    /// A triple term of RDF 1.2.
    TripleTerm,
}

impl Display for NodeKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            NodeKind::Iri => write!(f, "Iri"),
            NodeKind::Lit => write!(f, "Literal"),
            NodeKind::BNode => write!(f, "BlankNode"),
            NodeKind::BNodeOrIri => write!(f, "BlankNodeOrIri"),
            NodeKind::BNodeOrLit => write!(f, "BlankNodeOrLiteral"),
            NodeKind::IriOrLit => write!(f, "IriOrLiteral"),
            NodeKind::TripleTerm => write!(f, "TripleTerm"),
        }
    }
}

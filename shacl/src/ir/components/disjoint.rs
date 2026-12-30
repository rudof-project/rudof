use rudof_rdf::rdf_core::SHACLPath;
use std::fmt::{Display, Formatter};

/// sh:disjoint specifies the condition that the set of value nodes is disjoint
/// with the set of objects of the triples that have the focus node as subject
/// and the value of sh:disjoint, a predicate or a SHACL property path.
///
/// https://www.w3.org/TR/shacl/#DisjointConstraintComponent
#[derive(Debug, Clone)]
pub struct Disjoint {
    path: SHACLPath,
}

impl Disjoint {
    pub fn new(path: SHACLPath) -> Self {
        Disjoint { path }
    }

    pub fn path(&self) -> &SHACLPath {
        &self.path
    }
}

impl Display for Disjoint {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Disjoint: {}", self.path())
    }
}

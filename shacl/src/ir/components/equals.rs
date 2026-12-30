use rudof_rdf::rdf_core::SHACLPath;
use std::fmt::{Display, Formatter};

/// sh:equals specifies the condition that the set of all value nodes is equal
/// to the set of objects of the triples that have the focus node as subject and
/// the value of sh:equals, a predicate or a SHACL property path.
///
/// https://www.w3.org/TR/shacl/#EqualsConstraintComponent
#[derive(Debug, Clone)]
pub struct Equals {
    path: SHACLPath,
}

impl Equals {
    pub fn new(path: SHACLPath) -> Self {
        Equals { path }
    }

    pub fn path(&self) -> &SHACLPath {
        &self.path
    }
}

impl Display for Equals {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Equals: {}", self.path())
    }
}

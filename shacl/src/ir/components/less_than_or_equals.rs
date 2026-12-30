use rudof_rdf::rdf_core::SHACLPath;
use std::fmt::{Display, Formatter};

/// LessThanOrEquals Constraint Component.
///
/// sh:lessThanOrEquals specifies the condition that each value node is smaller
/// than or equal to all the objects of the triples that have the focus node
/// as subject and the value of sh:lessThanOrEquals, a predicate or a SHACL property path.
///
/// https://www.w3.org/TR/shacl/#LessThanOrEqualsConstraintComponent
#[derive(Debug, Clone)]
pub struct LessThanOrEquals {
    path: SHACLPath,
}

impl LessThanOrEquals {
    pub fn new(path: SHACLPath) -> Self {
        LessThanOrEquals { path }
    }

    pub fn path(&self) -> &SHACLPath {
        &self.path
    }
}

impl Display for LessThanOrEquals {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "LessThanOrEquals: {}", self.path())
    }
}

use rudof_rdf::rdf_core::SHACLPath;
use std::fmt::{Display, Formatter};

/// sh:lessThan specifies the condition that each value node is smaller than all
/// the objects of the triples that have the focus node as subject and the
/// value of sh:lessThan, a predicate or a SHACL property path.
///
/// https://www.w3.org/TR/shacl/#LessThanConstraintComponent
#[derive(Debug, Clone)]
pub struct LessThan {
    path: SHACLPath,
}

impl LessThan {
    pub fn new(path: SHACLPath) -> Self {
        LessThan { path }
    }

    pub fn path(&self) -> &SHACLPath {
        &self.path
    }
}

impl Display for LessThan {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "LessThan: {}", self.path())
    }
}

use itertools::Itertools;
use rudof_iri::IriS;
use std::fmt::{Display, Formatter};

/// `sh:rootClass` specifies that each value node is one of some classes, or a subclass of one of them.
///
/// https://www.w3.org/TR/shacl12-core/#RootClassConstraintComponent
#[derive(Debug, Clone)]
pub struct RootClass {
    classes: Vec<IriS>,
}

impl RootClass {
    pub fn new(classes: Vec<IriS>) -> Self {
        RootClass { classes }
    }

    pub fn classes(&self) -> &[IriS] {
        &self.classes
    }
}

impl Display for RootClass {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "RootClass: {}", self.classes().iter().join(", "))
    }
}

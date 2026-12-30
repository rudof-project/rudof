use itertools::Itertools;
use rudof_rdf::rdf_core::term::Object;
use std::fmt::{Display, Formatter};

/// The condition specified by sh:class is that each value node is a SHACL
/// instance of a given type, or of one of the types of a list.
///
/// https://www.w3.org/TR/shacl/#ClassConstraintComponent
#[derive(Debug, Clone)]
pub struct Class {
    classes: Vec<Object>,
}

impl Class {
    pub fn new(classes: Vec<Object>) -> Self {
        Class { classes }
    }

    pub fn classes(&self) -> &[Object] {
        &self.classes
    }
}

impl Display for Class {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Class: {}", self.classes().iter().join(" or "))
    }
}

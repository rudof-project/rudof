use crate::ir::ShapeLabelIdx;
use std::fmt::{Display, Formatter};

/// `sh:someValue` specifies that at least one value node conforms to a shape.
///
/// https://www.w3.org/TR/shacl12-core/#SomeValueConstraintComponent
#[derive(Debug, Clone)]
pub struct SomeValue {
    shape: ShapeLabelIdx,
}

impl SomeValue {
    pub fn new(shape: ShapeLabelIdx) -> Self {
        SomeValue { shape }
    }

    pub fn shape(&self) -> ShapeLabelIdx {
        self.shape
    }
}

impl Display for SomeValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "SomeValue [{}]", self.shape())
    }
}

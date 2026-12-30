use std::fmt::{Display, Formatter};

/// `sh:minListLength` specifies the minimum number of members of the value nodes, which are SHACL lists.
///
/// https://www.w3.org/TR/shacl12-core/#MinListLengthConstraintComponent
#[derive(Debug, Clone)]
pub struct MinListLength {
    min_list_length: isize,
}

impl MinListLength {
    pub fn new(min_list_length: isize) -> Self {
        MinListLength { min_list_length }
    }

    pub fn min_list_length(&self) -> isize {
        self.min_list_length
    }
}

impl Display for MinListLength {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "MinListLength: {}", self.min_list_length())
    }
}

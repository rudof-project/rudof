use std::fmt::{Display, Formatter};

/// `sh:maxListLength` specifies the maximum number of members of the value nodes, which are SHACL lists.
///
/// https://www.w3.org/TR/shacl12-core/#MaxListLengthConstraintComponent
#[derive(Debug, Clone)]
pub struct MaxListLength {
    max_list_length: isize,
}

impl MaxListLength {
    pub fn new(max_list_length: isize) -> Self {
        MaxListLength { max_list_length }
    }

    pub fn max_list_length(&self) -> isize {
        self.max_list_length
    }
}

impl Display for MaxListLength {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "MaxListLength: {}", self.max_list_length())
    }
}

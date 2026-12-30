use std::fmt::{Display, Formatter};

/// `sh:singleLine true` specifies that the value nodes have no line breaks.
///
/// https://www.w3.org/TR/shacl12-core/#SingleLineConstraintComponent
#[derive(Debug, Clone)]
pub struct SingleLine {
    single_line: bool,
}

impl SingleLine {
    pub fn new(single_line: bool) -> Self {
        SingleLine { single_line }
    }

    pub fn single_line(&self) -> bool {
        self.single_line
    }
}

impl Display for SingleLine {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "SingleLine: {}", self.single_line())
    }
}

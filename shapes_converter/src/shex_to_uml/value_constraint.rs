use super::{Name, UmlEntry};

#[derive(Debug, PartialEq, Clone, Default)]
pub enum ValueConstraint {
    #[default]
    Any,
    ValueSet(Vec<Name>),
    Datatype(Name),
    Facet(Vec<Name>),
    Ref(Name),
    Kind(Name),
    /// An instance of a class.
    Class(Name),
    /// A shape inside another constraint.
    Shape(Vec<UmlEntry>),
    None,
    And {
        values: Vec<ValueConstraint>,
    },
    Or {
        values: Vec<ValueConstraint>,
    },
    Not {
        value: Box<ValueConstraint>,
    },
}

impl ValueConstraint {
    pub fn datatype(name: Name) -> ValueConstraint {
        ValueConstraint::Datatype(name)
    }

    pub fn or(values: Vec<ValueConstraint>) -> ValueConstraint {
        ValueConstraint::Or { values }
    }

    pub fn and(values: Vec<ValueConstraint>) -> ValueConstraint {
        ValueConstraint::And { values }
    }

    /// Negates a value constraint.
    pub fn not_value(value: ValueConstraint) -> ValueConstraint {
        ValueConstraint::Not { value: Box::new(value) }
    }
}

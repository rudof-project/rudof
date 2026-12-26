use crate::Path;
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// A constraint on all the values of a [`Property`](crate::Property) together. In contrast, each
/// value alone satisfies a [`ValueConstraint`](crate::ValueConstraint).
///
/// The predicates are about the same focus node. ShEx and DCTAP do not have these constraints.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SetConstraint {
    /// Two values cannot have the same language tag.
    UniqueLang,
    /// The values are the same as the values of the predicate.
    Equals(IriS),
    /// No value is also a value of the predicate.
    Disjoint(IriS),
    /// All the values are also values of the path.
    SubsetOf(Path),
    /// Each value is less than each value of the predicate.
    LessThan(IriS),
    /// Each value is less than or equal to each value of the predicate.
    LessThanOrEquals(IriS),
}

impl SetConstraint {
    /// Its key in the YAML syntax. It is also its local name in SHACL.
    pub fn name(&self) -> &'static str {
        match self {
            SetConstraint::UniqueLang => "uniqueLang",
            SetConstraint::Equals(_) => "equals",
            SetConstraint::Disjoint(_) => "disjoint",
            SetConstraint::SubsetOf(_) => "subsetOf",
            SetConstraint::LessThan(_) => "lessThan",
            SetConstraint::LessThanOrEquals(_) => "lessThanOrEquals",
        }
    }

    /// The other path, if any.
    pub fn path(&self) -> Option<Path> {
        match self {
            SetConstraint::UniqueLang => None,
            SetConstraint::SubsetOf(path) => Some(path.clone()),
            SetConstraint::Equals(predicate)
            | SetConstraint::Disjoint(predicate)
            | SetConstraint::LessThan(predicate)
            | SetConstraint::LessThanOrEquals(predicate) => Some(predicate.clone().into()),
        }
    }
}

impl Display for SetConstraint {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.path() {
            Some(path) => write!(f, "{}({path})", self.name()),
            None => f.write_str(self.name()),
        }
    }
}

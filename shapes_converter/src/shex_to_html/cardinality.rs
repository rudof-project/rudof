// use serde::Serialize;
use serde::ser::{Serialize, Serializer};

#[derive(Debug, PartialEq, Clone, Default)]
pub enum Cardinality {
    #[default]
    OneOne,

    Star,
    Plus,
    Optional,
    Range(u32, u32),
    AtLeast(u32),
    Fixed(u32),
}

impl Serialize for Cardinality {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Cardinality::OneOne => serializer.serialize_str("Exactly one"),
            Cardinality::Star => serializer.serialize_str("Zero or more"),
            Cardinality::Plus => serializer.serialize_str("One or more"),
            Cardinality::Optional => serializer.serialize_str("Zero or one (optional)"),
            Cardinality::Range(min, max) => serializer.serialize_str(&format!("From {min} to {max}")),
            Cardinality::AtLeast(min) => serializer.serialize_str(&format!("{min} or more")),
            Cardinality::Fixed(n) => serializer.serialize_str(&format!("Exactly {n}")),
        }
    }
}

impl From<coshamo::Cardinality> for Cardinality {
    fn from(cardinality: coshamo::Cardinality) -> Self {
        match (cardinality.min(), cardinality.max()) {
            (1, Some(1)) => Cardinality::OneOne,
            (0, None) => Cardinality::Star,
            (1, None) => Cardinality::Plus,
            (min, None) => Cardinality::AtLeast(min),
            (0, Some(1)) => Cardinality::Optional,
            (min, Some(max)) if min == max => Cardinality::Fixed(max),
            (min, Some(max)) => Cardinality::Range(min, max),
        }
    }
}

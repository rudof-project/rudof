use std::fmt::Display;

#[derive(Debug, PartialEq, Clone, Default)]
pub enum UmlCardinality {
    #[default]
    OneOne,

    Star,
    Plus,
    Optional,
    Range(u32, u32),
    AtLeast(u32),
    Fixed(u32),
}

impl Display for UmlCardinality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UmlCardinality::OneOne => write!(f, "1..1"),
            UmlCardinality::Star => write!(f, "0..*"),
            UmlCardinality::Plus => write!(f, "1..*"),
            UmlCardinality::Optional => write!(f, "0..1"),
            UmlCardinality::Range(min, max) => write!(f, "{min}..{max}"),
            UmlCardinality::AtLeast(min) => write!(f, "{min}..*"),
            UmlCardinality::Fixed(n) => write!(f, "{n}"),
        }
    }
}

impl From<coshamo::Cardinality> for UmlCardinality {
    fn from(cardinality: coshamo::Cardinality) -> Self {
        match (cardinality.min(), cardinality.max()) {
            (1, Some(1)) => UmlCardinality::OneOne,
            (0, None) => UmlCardinality::Star,
            (1, None) => UmlCardinality::Plus,
            (min, None) => UmlCardinality::AtLeast(min),
            (0, Some(1)) => UmlCardinality::Optional,
            (min, Some(max)) if min == max => UmlCardinality::Fixed(max),
            (min, Some(max)) => UmlCardinality::Range(min, max),
        }
    }
}

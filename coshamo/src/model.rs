use crate::CoShaMoError;
use indexmap::IndexMap;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_iri::error::IriSError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// Common Shapes Model: a set of shapes by label.
#[derive(Clone, Debug, Default)]
pub struct CoShaMo {
    prefixmap: PrefixMap,
    shapes: IndexMap<ShapeLabel, Shape>,
}

impl CoShaMo {
    pub fn new() -> Self {
        Self::default()
    }

    /// The prefixes only abbreviate names when the model is written.
    #[must_use]
    pub fn with_prefixmap(mut self, prefixmap: PrefixMap) -> Self {
        self.prefixmap = prefixmap;
        self
    }

    pub fn prefixmap(&self) -> &PrefixMap {
        &self.prefixmap
    }

    pub fn add_shape(&mut self, label: ShapeLabel, shape: Shape) -> Result<(), CoShaMoError> {
        if self.shapes.contains_key(&label) {
            return Err(CoShaMoError::DuplicatedShape {
                label: label.to_string(),
            });
        }
        self.shapes.insert(label, shape);
        Ok(())
    }

    /// The shapes. The order is kept, but it is not part of the equality.
    pub fn shapes(&self) -> &IndexMap<ShapeLabel, Shape> {
        &self.shapes
    }

    pub fn shape(&self, label: &ShapeLabel) -> Option<&Shape> {
        self.shapes.get(label)
    }
}

/// The constraints on a focus node. By default, a shape is open: it says nothing about other
/// predicates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    properties: IndexMap<IriS, Property>,
    closed: bool,
    target_classes: BTreeSet<IriS>,
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the constraints on a predicate, and returns the ones that they replace, if any.
    pub fn add_property(&mut self, predicate: IriS, property: Property) -> Option<Property> {
        self.properties.insert(predicate, property)
    }

    /// The properties by predicate. The order is kept, but it is not part of the equality.
    pub fn properties(&self) -> &IndexMap<IriS, Property> {
        &self.properties
    }

    #[must_use]
    pub fn with_closed(mut self, closed: bool) -> Self {
        self.closed = closed;
        self
    }

    /// If true, a focus node only has the predicates in [`Self::properties`].
    pub fn closed(&self) -> bool {
        self.closed
    }

    #[must_use]
    pub fn with_target_classes(mut self, classes: impl IntoIterator<Item = IriS>) -> Self {
        self.target_classes = classes.into_iter().collect();
        self
    }

    /// The classes whose instances are validated with this shape. They do not change which nodes
    /// conform to it.
    pub fn target_classes(&self) -> &BTreeSet<IriS> {
        &self.target_classes
    }
}

/// How many values a predicate has, and the constraint that all of them satisfy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Property {
    value: ValueConstraint,
    cardinality: Cardinality,
}

impl Property {
    pub fn new(value: ValueConstraint, cardinality: Cardinality) -> Self {
        Property { value, cardinality }
    }

    pub fn value(&self) -> &ValueConstraint {
        &self.value
    }

    pub fn cardinality(&self) -> Cardinality {
        self.cardinality
    }

    /// The property that satisfies both properties.
    #[must_use]
    pub fn and(self, other: Property) -> Property {
        let (c1, c2) = (self.cardinality, other.cardinality);
        let max = match (c1.max, c2.max) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Property {
            value: ValueConstraint::and([self.value, other.value]),
            cardinality: Cardinality::new(c1.min.max(c2.min), max),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ValueConstraint {
    #[default]
    Any,
    Datatype(IriS),
    NodeKind(NodeKind),
    /// An instance of a class. ShEx only sees the types in the data. SHACL also uses
    /// `rdfs:subClassOf`.
    Class(IriS),
    Ref(ShapeLabel),
    /// All the constraints. [`ValueConstraint::and`] builds it.
    And(BTreeSet<ValueConstraint>),
}

impl ValueConstraint {
    /// The conjunction of some constraints, in its simplest form.
    pub fn and(constraints: impl IntoIterator<Item = ValueConstraint>) -> Self {
        let constraints: Vec<_> = constraints.into_iter().collect();
        let mut conjuncts: BTreeSet<_> = constraints.iter().flat_map(Self::conjuncts).cloned().collect();
        if conjuncts.len() > 1 {
            ValueConstraint::And(conjuncts)
        } else {
            conjuncts.pop_first().unwrap_or_default()
        }
    }

    /// The constraints that a value must satisfy. None of them is `Any` or `And`.
    pub fn conjuncts(&self) -> Vec<&ValueConstraint> {
        match self {
            ValueConstraint::Any => Vec::new(),
            ValueConstraint::And(constraints) => constraints.iter().flat_map(Self::conjuncts).collect(),
            other => vec![other],
        }
    }
}

impl Display for ValueConstraint {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ValueConstraint::Any => write!(f, "_"),
            ValueConstraint::Datatype(iri) => write!(f, "{iri}"),
            ValueConstraint::NodeKind(nk) => write!(f, "nodekind({nk})"),
            ValueConstraint::Class(iri) => write!(f, "class({iri})"),
            ValueConstraint::Ref(label) => write!(f, "@{label}"),
            ValueConstraint::And(constraints) => {
                let constraints: Vec<_> = constraints.iter().map(ToString::to_string).collect();
                f.write_str(&constraints.join(" AND "))
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NodeKind {
    #[serde(rename = "IRI")]
    Iri,
    BNode,
    Literal,
    /// An IRI or a blank node.
    NonLiteral,
    BNodeOrLiteral,
    #[serde(rename = "IRIOrLiteral")]
    IriOrLiteral,
}

impl NodeKind {
    const ALL: [NodeKind; 6] = [
        NodeKind::Iri,
        NodeKind::BNode,
        NodeKind::Literal,
        NodeKind::NonLiteral,
        NodeKind::BNodeOrLiteral,
        NodeKind::IriOrLiteral,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Iri => "IRI",
            NodeKind::BNode => "BNode",
            NodeKind::Literal => "Literal",
            NodeKind::NonLiteral => "NonLiteral",
            NodeKind::BNodeOrLiteral => "BNodeOrLiteral",
            NodeKind::IriOrLiteral => "IRIOrLiteral",
        }
    }
}

impl Display for NodeKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for NodeKind {
    type Err = CoShaMoError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL.into_iter().find(|nk| nk.as_str() == s).ok_or_else(|| {
            let expected = Self::ALL.map(NodeKind::as_str).join(", ");
            CoShaMoError::invalid_document(format!("unknown node kind {s}, expected one of {expected}"))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum ShapeLabel {
    Iri(IriS),
    BNode(String),
}

impl Display for ShapeLabel {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ShapeLabel::Iri(iri) => write!(f, "{iri}"),
            ShapeLabel::BNode(id) => write!(f, "_:{id}"),
        }
    }
}

impl From<ShapeLabel> for String {
    fn from(label: ShapeLabel) -> Self {
        label.to_string()
    }
}

impl TryFrom<String> for ShapeLabel {
    type Error = IriSError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        match s.strip_prefix("_:") {
            Some(id) => Ok(ShapeLabel::BNode(id.to_owned())),
            None => Ok(ShapeLabel::Iri(IriS::from_str(&s)?)),
        }
    }
}

/// The number of values: `min..max`, `min..*` if there is no maximum, or `n` for `n..n`.
///
/// The default is exactly one, as in ShEx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cardinality {
    min: u32,
    max: Option<u32>,
}

impl Cardinality {
    pub const ONE: Cardinality = Cardinality { min: 1, max: Some(1) };

    /// `max` is `None` if there is no maximum.
    pub fn new(min: u32, max: Option<u32>) -> Self {
        Cardinality { min, max }
    }

    pub fn min(self) -> u32 {
        self.min
    }

    pub fn max(self) -> Option<u32> {
        self.max
    }
}

impl Default for Cardinality {
    fn default() -> Self {
        Self::ONE
    }
}

impl Display for Cardinality {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.max {
            Some(max) if max == self.min => write!(f, "{max}"),
            Some(max) => write!(f, "{}..{max}", self.min),
            None => write!(f, "{}..*", self.min),
        }
    }
}

impl FromStr for Cardinality {
    type Err = CoShaMoError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let number = |n: &str| {
            n.parse::<u32>().map_err(|_| CoShaMoError::InvalidCardinality {
                cardinality: s.to_owned(),
            })
        };
        let (min, max) = match s.split_once("..") {
            None => (number(s)?, Some(number(s)?)),
            Some((min, "*")) => (number(min)?, None),
            Some((min, max)) => (number(min)?, Some(number(max)?)),
        };
        Ok(Cardinality { min, max })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardinality_round_trip() {
        for s in ["0", "1", "0..1", "2..5", "0..*", "2..*"] {
            assert_eq!(s.parse::<Cardinality>().unwrap().to_string(), s);
        }
        assert_eq!("1..1".parse::<Cardinality>().unwrap(), Cardinality::ONE);
    }

    #[test]
    fn invalid_cardinalities() {
        for s in ["", "*", "-1", "1..", "..1", "1..x"] {
            assert!(s.parse::<Cardinality>().is_err(), "{s} should be rejected");
        }
    }

    #[test]
    fn and_is_simplified() {
        let iri = ValueConstraint::NodeKind(NodeKind::Iri);
        let shape = ValueConstraint::Ref(ShapeLabel::BNode("s".to_owned()));
        let both = ValueConstraint::and([shape.clone(), iri.clone()]);
        assert_eq!(both, ValueConstraint::and([iri.clone(), shape.clone()]));
        assert_eq!(both.to_string(), "nodekind(IRI) AND @_:s");
        assert_eq!(both, ValueConstraint::and([both.clone(), iri.clone()]));
        assert_eq!(iri, ValueConstraint::and([iri.clone(), ValueConstraint::Any]));
        assert_eq!(ValueConstraint::and([]), ValueConstraint::Any);
    }

    #[test]
    fn and_of_properties_intersects_cardinalities() {
        let property = |min, max| Property::new(ValueConstraint::Any, Cardinality::new(min, max));
        assert_eq!(property(1, None).and(property(0, Some(3))), property(1, Some(3)));
        assert_eq!(property(0, Some(2)).and(property(0, Some(3))), property(0, Some(2)));
        assert_eq!(property(1, None).and(property(2, None)), property(2, None));
    }

    #[test]
    fn duplicated_shapes_are_rejected() {
        let label = ShapeLabel::BNode("s".to_owned());
        let mut coshamo = CoShaMo::new();
        coshamo.add_shape(label.clone(), Shape::new()).unwrap();
        assert!(coshamo.add_shape(label, Shape::new()).is_err());
    }
}

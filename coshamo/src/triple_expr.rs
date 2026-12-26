use crate::{Cardinality, Path, Property, ValueConstraint};
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter};

/// A triple expression of ShEx. It matches a set of triples of the focus node.
///
/// Its operators are additive: each triple matches only one [`TripleExpr::Property`]. For example,
/// `:p xsd:string ; :p xsd:integer` needs one string and one integer. In contrast, the constraints
/// of a [`Shape`](crate::Shape) are conjunctive, as in SHACL: each one is about all the triples with
/// its paths.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TripleExpr {
    /// Some triples with a path. The cardinality of the property is their number.
    Property(Path, Property),
    /// Triples for each of the expressions, several times. [`TripleExpr::each_of`] builds it.
    EachOf(Vec<TripleExpr>, Cardinality),
    /// Triples for one of the expressions, several times. [`TripleExpr::one_of`] builds it.
    OneOf(Vec<TripleExpr>, Cardinality),
}

impl TripleExpr {
    /// The group `(e1 ; e2 ; ...){cardinality}` in its simplest form.
    pub fn each_of(expressions: impl IntoIterator<Item = TripleExpr>, cardinality: Cardinality) -> Self {
        let mut properties: BTreeMap<(Path, ValueConstraint), Property> = BTreeMap::new();
        let mut groups = Vec::new();
        for expression in expressions {
            let members = match expression {
                TripleExpr::EachOf(members, Cardinality::ONE) => members,
                other => vec![other],
            };
            for member in members {
                match member {
                    TripleExpr::Property(path, property) => {
                        properties
                            .entry((path, property.value().clone()))
                            .and_modify(|previous| {
                                let total = previous.cardinality().plus(property.cardinality());
                                *previous = previous.clone().and(property.clone()).with_cardinality(total);
                            })
                            .or_insert(property);
                    },
                    group => groups.push(group),
                }
            }
        }
        let mut members: Vec<_> = properties
            .into_iter()
            .map(|((path, _), property)| TripleExpr::Property(path, property))
            .chain(groups)
            .collect();
        simplify_others(&mut members);
        members.sort();
        if members.len() == 1 {
            members.remove(0).repeat(cardinality)
        } else {
            TripleExpr::EachOf(members, cardinality)
        }
    }

    /// The group `(e1 | e2 | ...){cardinality}` in its simplest form.
    pub fn one_of(expressions: impl IntoIterator<Item = TripleExpr>, cardinality: Cardinality) -> Self {
        let mut members = BTreeSet::new();
        for expression in expressions {
            match expression {
                TripleExpr::OneOf(expressions, Cardinality::ONE) => members.extend(expressions),
                other => _ = members.insert(other),
            }
        }
        if members.len() == 1 {
            return Self::each_of(members, cardinality);
        }
        let members: Vec<_> = members.into_iter().collect();
        // (e1 | e2)* is the same as e1* ; e2*
        if cardinality == Cardinality::ANY {
            let repeated: Vec<_> = members.iter().map(|e| e.clone().repeat(cardinality)).collect();
            if repeated.iter().all(|e| matches!(e, TripleExpr::Property(..))) {
                return Self::each_of(repeated, Cardinality::ONE);
            }
        }
        TripleExpr::OneOf(members, cardinality)
    }

    /// Accepts the triples with the path that match no property of the expression, as `EXTRA`
    /// does in ShEx.
    #[must_use]
    pub(crate) fn with_extra(self, path: Path) -> Self {
        let others = others(&self.values_of(&path));
        // In ShEx, a value cannot be extra if it could match a constraint
        if others == ValueConstraint::Any.negate() {
            return self;
        }
        let extra = TripleExpr::Property(path, Property::new(others, Cardinality::ANY));
        Self::each_of([self, extra], Cardinality::ONE)
    }

    /// The opposite of [`Self::with_extra`]: the expression without its extra triples, and their
    /// predicates. ShEx has no `EXTRA` for inverse paths.
    pub(crate) fn split_extra(&self) -> (Self, BTreeSet<IriS>) {
        let TripleExpr::EachOf(members, Cardinality::ONE) = self else {
            return (self.clone(), BTreeSet::new());
        };
        let is_extra = |member: &TripleExpr| match member {
            TripleExpr::Property(path, property)
                if !path.is_inverse() && property.cardinality() == Cardinality::ANY =>
            {
                let rest = members.iter().filter(|other| *other != member).cloned();
                let rest = TripleExpr::EachOf(rest.collect(), Cardinality::ONE);
                !rest.values_of(path).is_empty() && rest.with_extra(path.clone()) == *self
            },
            _ => false,
        };
        let (extra, rest): (Vec<_>, Vec<_>) = members.iter().cloned().partition(is_extra);
        let paths = extra.iter().flat_map(Self::paths);
        let predicates = paths.map(|path| path.predicate().clone()).collect();
        (Self::each_of(rest, Cardinality::ONE), predicates)
    }

    /// Adds the properties of the expression, without the extra triples. Their cardinalities are for
    /// all the repetitions of the expression.
    pub(crate) fn collect_ranges(&self, repetitions: Cardinality, properties: &mut Vec<(Path, Property)>) {
        let product = |a: Cardinality, b: Cardinality| {
            let max = match (a.max(), b.max()) {
                (Some(0), _) | (_, Some(0)) => Some(0),
                (a, b) => a.zip(b).map(|(a, b)| a.saturating_mul(b)),
            };
            Cardinality::new(a.min().saturating_mul(b.min()), max)
        };
        match self.split_extra().0 {
            TripleExpr::Property(path, property) => {
                let cardinality = product(property.cardinality(), repetitions);
                properties.push((path, property.with_cardinality(cardinality)));
            },
            TripleExpr::EachOf(members, cardinality) => {
                let repetitions = product(cardinality, repetitions);
                members.iter().for_each(|e| e.collect_ranges(repetitions, properties));
            },
            TripleExpr::OneOf(members, cardinality) => {
                // The triples can match another member
                let repetitions = Cardinality::new(0, product(cardinality, repetitions).max());
                members.iter().for_each(|e| e.collect_ranges(repetitions, properties));
            },
        }
    }

    /// The constraints of the properties with a path.
    fn values_of(&self, path: &Path) -> Vec<&ValueConstraint> {
        let properties = self.properties().into_iter();
        properties
            .filter(|(p, _)| *p == path)
            .map(|(_, property)| property.value())
            .collect()
    }

    fn repeat(self, cardinality: Cardinality) -> Self {
        match self {
            TripleExpr::Property(path, property) => match property.cardinality().times(cardinality) {
                Some(count) => TripleExpr::Property(path, property.with_cardinality(count)),
                None => TripleExpr::EachOf(vec![TripleExpr::Property(path, property)], cardinality),
            },
            TripleExpr::EachOf(members, own) => match own.times(cardinality) {
                Some(count) => TripleExpr::EachOf(members, count),
                None => TripleExpr::EachOf(vec![TripleExpr::EachOf(members, own)], cardinality),
            },
            TripleExpr::OneOf(members, own) => match own.times(cardinality) {
                Some(count) => TripleExpr::OneOf(members, count),
                None => TripleExpr::EachOf(vec![TripleExpr::OneOf(members, own)], cardinality),
            },
        }
    }

    /// Builds the expression again, in case that it does not come from the functions of this type.
    pub(crate) fn simplify(self) -> Self {
        let all = |members: Vec<TripleExpr>| members.into_iter().map(Self::simplify).collect::<Vec<_>>();
        match self {
            TripleExpr::Property(..) => self,
            TripleExpr::EachOf(members, cardinality) => Self::each_of(all(members), cardinality),
            TripleExpr::OneOf(members, cardinality) => Self::one_of(all(members), cardinality),
        }
    }

    /// The parts of the expression that have no paths in common. A node has the triples of the
    /// expression if it has the triples of all its parts.
    pub(crate) fn independent_parts(self) -> Vec<TripleExpr> {
        let members = match self.simplify() {
            TripleExpr::EachOf(members, Cardinality::ONE) => members,
            other => vec![other],
        };
        let mut parts: Vec<(BTreeSet<Path>, Vec<TripleExpr>)> = Vec::new();
        for member in members {
            let mut paths = member.paths();
            let mut group = vec![member];
            let (related, others): (Vec<_>, Vec<_>) =
                parts.into_iter().partition(|(other, _)| !other.is_disjoint(&paths));
            for (other, members) in related {
                paths.extend(other);
                group.extend(members);
            }
            parts = others;
            parts.push((paths, group));
        }
        let parts = parts.into_iter();
        parts.map(|(_, group)| Self::each_of(group, Cardinality::ONE)).collect()
    }

    /// The properties inside the expression.
    pub fn properties(&self) -> Vec<(&Path, &Property)> {
        match self {
            TripleExpr::Property(path, property) => vec![(path, property)],
            TripleExpr::EachOf(members, _) | TripleExpr::OneOf(members, _) => {
                members.iter().flat_map(Self::properties).collect()
            },
        }
    }

    /// The paths of the expression. Every triple with one of them must match a property.
    pub fn paths(&self) -> BTreeSet<Path> {
        self.properties().into_iter().map(|(p, _)| p.clone()).collect()
    }
}

/// The values that satisfy none of the constraints.
fn others(values: &[&ValueConstraint]) -> ValueConstraint {
    ValueConstraint::or(values.iter().copied().cloned()).negate()
}

/// If the other properties with a path have no maximum, `:p IRI + ; :p NOT IRI *` is the same as
/// `:p IRI + ; :p . *`.
fn simplify_others(members: &mut [TripleExpr]) {
    for i in 0..members.len() {
        let TripleExpr::Property(path, property) = &members[i] else {
            continue;
        };
        if property.cardinality() != Cardinality::ANY || property.value().is_any() {
            continue;
        }
        let mut values = Vec::new();
        let mut is_unbounded = true;
        for (j, member) in members.iter().enumerate() {
            match member {
                TripleExpr::Property(p, other) if j != i && p == path => {
                    values.push(other.value());
                    is_unbounded &= other.cardinality().max().is_none();
                },
                TripleExpr::Property(..) => {},
                group => is_unbounded &= !group.paths().contains(path),
            }
        }
        if is_unbounded && !values.is_empty() && others(&values) == *property.value() {
            let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
            let any = any.with_annotations(property.annotations().clone());
            members[i] = TripleExpr::Property(path.clone(), any);
        }
    }
}

impl Display for TripleExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let (members, separator, cardinality) = match self {
            TripleExpr::Property(path, property) => {
                return write!(f, "{path} {} {}", property.value(), property.cardinality());
            },
            TripleExpr::EachOf(members, cardinality) => (members, " ; ", cardinality),
            TripleExpr::OneOf(members, cardinality) => (members, " | ", cardinality),
        };
        let members: Vec<_> = members.iter().map(ToString::to_string).collect();
        write!(f, "({}) {cardinality}", members.join(separator))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NodeKind, Shape};

    fn property(predicate: &str, node_kind: NodeKind, cardinality: &str) -> TripleExpr {
        let property = Property::new(ValueConstraint::NodeKind(node_kind), cardinality.parse().unwrap());
        TripleExpr::Property(IriS::new_unchecked(predicate).into(), property)
    }

    #[test]
    fn the_ranges_count_all_the_repetitions() {
        let p = |name, cardinality| property(name, NodeKind::Iri, cardinality);
        let ranges = |expression: TripleExpr| {
            let mut properties = Vec::new();
            expression.collect_ranges(Cardinality::ONE, &mut properties);
            let text = |(path, property): (Path, Property)| format!("{} {}", path.predicate(), property.cardinality());
            properties.into_iter().map(text).collect::<Vec<_>>()
        };
        let twice = Cardinality::new(2, Some(2));
        let group = TripleExpr::EachOf(vec![p("p", "1..3"), p("q", "0..*")], twice);
        assert_eq!(ranges(group.clone()), ["p 2..6", "q 0..*"]);
        let choice = TripleExpr::OneOf(vec![group, p("r", "1")], twice);
        assert_eq!(ranges(choice), ["p 0..12", "q 0..*", "r 0..2"]);
    }

    #[test]
    fn groups_are_simplified() {
        let (iri, literal) = (NodeKind::Iri, NodeKind::Literal);
        let p = |cardinality| property("p", iri, cardinality);
        let one = Cardinality::ONE;
        assert_eq!(TripleExpr::each_of([p("1"), p("0..2")], one), p("1..3"));
        assert_eq!(TripleExpr::each_of([p("1")], "0..*".parse().unwrap()), p("0..*"));
        assert_eq!(TripleExpr::one_of([p("1"), p("1")], one), p("1"));

        let group = |cardinality: &str| {
            TripleExpr::each_of([p("1"), property("p", literal, "1")], cardinality.parse().unwrap())
        };
        assert_eq!(
            TripleExpr::each_of([group("1"), property("q", iri, "1")], one),
            TripleExpr::each_of([property("p", literal, "1"), property("q", iri, "1"), p("1")], one)
        );
        assert_eq!(
            TripleExpr::each_of([group("2")], "0..*".parse().unwrap()).to_string(),
            "((p nodekind(IRI) 1 ; p nodekind(Literal) 1) 2) 0..*"
        );
        assert_eq!(
            TripleExpr::each_of([group("0..1")], "0..*".parse().unwrap()),
            group("0..*")
        );

        assert_eq!(
            TripleExpr::one_of([p("1"), property("q", iri, "1")], Cardinality::ANY),
            TripleExpr::each_of([p("0..*"), property("q", iri, "0..*")], one)
        );
        assert_eq!(
            TripleExpr::one_of([p("2"), property("q", iri, "1")], Cardinality::ANY).to_string(),
            "(p nodekind(IRI) 2 | q nodekind(IRI) 1) 0..*"
        );
    }

    #[test]
    fn a_shape_has_the_independent_parts_of_an_expression() {
        let mut shape = Shape::new();
        shape.add_triple_expr(TripleExpr::EachOf(
            vec![
                property("p", NodeKind::Iri, "1"),
                property("q", NodeKind::Iri, "1"),
                TripleExpr::OneOf(
                    vec![property("p", NodeKind::Literal, "1"), property("r", NodeKind::Iri, "1")],
                    Cardinality::ONE,
                ),
                property("s", NodeKind::Iri, "1"),
            ],
            Cardinality::ONE,
        ));
        let predicates: Vec<_> = shape
            .properties()
            .keys()
            .map(|path| path.predicate().as_str())
            .collect();
        assert_eq!(predicates, ["q", "s"]);
        let expressions: Vec<_> = shape.expressions().iter().map(ToString::to_string).collect();
        assert_eq!(
            expressions,
            ["(p nodekind(IRI) 1 ; (p nodekind(Literal) 1 | r nodekind(IRI) 1) 1) 1"]
        );
    }
}

use crate::{Cardinality, OrderedSet, Path, Property, TripleTerm, ValueConstraint};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter};

/// A triple expression of ShEx. It matches a set of triples of the focus node.
///
/// Its operators are additive: each triple matches only one [`TripleExpr::Property`]. For example,
/// `:p xsd:string ; :p xsd:integer` needs one string and one integer. In contrast, the constraints
/// of a [`Shape`](crate::Shape) are conjunctive, as in SHACL: each one is about all the triples with
/// its paths.
///
/// The order of the members of a group is kept, but it is not part of the equality.
// Most expressions are properties, so a box for them would not save memory
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TripleExpr {
    /// Some triples with a path. The cardinality of the property is their number.
    Property(Path, Property),
    /// Triples for each of the expressions, several times. [`TripleExpr::each_of`] builds it.
    EachOf(Vec<TripleExpr>, Cardinality),
    /// Triples for one of the expressions, several times. [`TripleExpr::one_of`] builds it.
    OneOf(Vec<TripleExpr>, Cardinality),
}

impl Ord for TripleExpr {
    fn cmp(&self, other: &Self) -> Ordering {
        type Group<'a> = (&'a Vec<TripleExpr>, &'a Cardinality);
        fn compare(a: Group, b: Group) -> Ordering {
            let sorted = |members: &'_ [TripleExpr]| {
                let mut positions: Vec<_> = (0..members.len()).collect();
                positions.sort_by(|i, j| members[*i].cmp(&members[*j]));
                positions
            };
            let (first, second) = (sorted(a.0), sorted(b.0));
            let members = first.iter().map(|i| &a.0[*i]).cmp(second.iter().map(|i| &b.0[*i]));
            members.then_with(|| a.1.cmp(b.1))
        }
        match (self, other) {
            (TripleExpr::Property(path1, property1), TripleExpr::Property(path2, property2)) => {
                (path1, property1).cmp(&(path2, property2))
            },
            (TripleExpr::EachOf(m1, c1), TripleExpr::EachOf(m2, c2))
            | (TripleExpr::OneOf(m1, c1), TripleExpr::OneOf(m2, c2)) => compare((m1, c1), (m2, c2)),
            (TripleExpr::Property(..), _) | (TripleExpr::EachOf(..), TripleExpr::OneOf(..)) => Ordering::Less,
            _ => Ordering::Greater,
        }
    }
}

impl PartialOrd for TripleExpr {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for TripleExpr {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for TripleExpr {}

impl TripleExpr {
    /// The group `(e1 ; e2 ; ...){cardinality}` in its simplest form.
    pub fn each_of(expressions: impl IntoIterator<Item = TripleExpr>, cardinality: Cardinality) -> Self {
        let mut positions: BTreeMap<(Path, ValueConstraint, ValueConstraint), usize> = BTreeMap::new();
        let mut result: Vec<TripleExpr> = Vec::new();
        for expression in expressions {
            let members = match expression {
                TripleExpr::EachOf(members, Cardinality::ONE) => members,
                other => vec![other],
            };
            for member in members {
                match member {
                    TripleExpr::Property(path, property) => {
                        let position = *positions
                            .entry((path.clone(), property.value().clone(), property.triple().clone()))
                            .or_insert(result.len());
                        if let Some(TripleExpr::Property(_, previous)) = result.get_mut(position) {
                            let total = previous.cardinality().plus(property.cardinality());
                            *previous = previous.clone().and(property).with_cardinality(total);
                        } else {
                            result.push(TripleExpr::Property(path, property));
                        }
                    },
                    group => result.push(group),
                }
            }
        }
        let mut members = result;
        simplify_others(&mut members);
        if members.len() == 1 {
            members.remove(0).repeat(cardinality)
        } else {
            TripleExpr::EachOf(members, cardinality)
        }
    }

    /// The group `(e1 | e2 | ...){cardinality}` in its simplest form.
    pub fn one_of(expressions: impl IntoIterator<Item = TripleExpr>, cardinality: Cardinality) -> Self {
        let mut members = OrderedSet::new();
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
    pub fn with_extra(self, path: Path) -> Self {
        // In ShEx, a value cannot be extra if it could match a constraint
        match others(&self.properties_of(&path)) {
            Some(others) => {
                let extra = TripleExpr::Property(path, others);
                Self::each_of([self, extra], Cardinality::ONE)
            },
            None => self,
        }
    }

    /// The opposite of [`Self::with_extra`]: the expression without its extra triples, and their
    /// paths. ShEx has no `EXTRA` for inverse paths.
    pub fn split_extra(&self) -> (Self, BTreeSet<Path>) {
        let TripleExpr::EachOf(members, Cardinality::ONE) = self else {
            return (self.clone(), BTreeSet::new());
        };
        let is_extra = |member: &TripleExpr| match member {
            TripleExpr::Property(path, property)
                if path.can_be_extra() && property.cardinality() == Cardinality::ANY =>
            {
                let rest = members.iter().filter(|other| *other != member).cloned();
                let rest = TripleExpr::EachOf(rest.collect(), Cardinality::ONE);
                !rest.properties_of(path).is_empty() && rest.with_extra(path.clone()) == *self
            },
            _ => false,
        };
        let (extra, rest): (Vec<_>, Vec<_>) = members.iter().cloned().partition(is_extra);
        let paths = extra.iter().flat_map(Self::paths).collect();
        (Self::each_of(rest, Cardinality::ONE), paths)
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

    fn properties_of(&self, path: &Path) -> Vec<&Property> {
        let properties = self.properties().into_iter();
        properties
            .filter(|(p, _)| *p == path)
            .map(|(_, property)| property)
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

    /// The parts of the expression that have no triples in common. A node has the triples of the
    /// expression if it has the triples of all its parts.
    pub(crate) fn independent_parts(self) -> Vec<TripleExpr> {
        let members = match self.simplify() {
            TripleExpr::EachOf(members, Cardinality::ONE) => members,
            other => vec![other],
        };
        // The members have their positions
        let mut parts: Vec<(BTreeSet<Path>, Vec<(usize, TripleExpr)>)> = Vec::new();
        for (position, member) in members.into_iter().enumerate() {
            let mut paths = member.paths();
            let mut group = vec![(position, member)];
            let is_related = |other: &BTreeSet<Path>| other.iter().any(|p| paths.iter().any(|path| p.overlaps(path)));
            let (related, others): (Vec<_>, Vec<_>) = parts.into_iter().partition(|(other, _)| is_related(other));
            for (other, members) in related {
                paths.extend(other);
                group.extend(members);
            }
            parts = others;
            parts.push((paths, group));
        }
        let mut parts: Vec<_> = parts.into_iter().map(|(_, group)| group).collect();
        parts
            .iter_mut()
            .for_each(|group| group.sort_by_key(|(position, _)| *position));
        parts.sort_by_key(|group| group.first().map(|(position, _)| *position));
        let parts = parts.into_iter();
        parts
            .map(|group| Self::each_of(group.into_iter().map(|(_, member)| member), Cardinality::ONE))
            .collect()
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

/// Any number of triples that match none of the properties. `None` if every triple matches one.
fn others(properties: &[&Property]) -> Option<Property> {
    let nothing = ValueConstraint::Any.negate();
    if properties.iter().all(|property| property.triple().is_any()) {
        let value = ValueConstraint::or(properties.iter().map(|p| p.value().clone())).negate();
        return (value != nothing).then(|| Property::new(value, Cardinality::ANY));
    }
    // A triple does not match if its value or its reifiers are wrong. The value is the object of
    // the triple term.
    let triples = properties.iter().map(|property| {
        let object = match property.value() {
            ValueConstraint::Any => ValueConstraint::Any,
            value => ValueConstraint::from(TripleTerm {
                object: value.clone(),
                ..TripleTerm::default()
            }),
        };
        ValueConstraint::and([object, property.triple().clone()])
    });
    let triple = ValueConstraint::or(triples).negate();
    let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
    (triple != nothing).then(|| any.with_triple(triple))
}

/// If the other properties with a path have no maximum, `:p IRI + ; :p NOT IRI *` is the same as
/// `:p IRI + ; :p . *`.
fn simplify_others(members: &mut [TripleExpr]) {
    for i in 0..members.len() {
        let TripleExpr::Property(path, property) = &members[i] else {
            continue;
        };
        if property.cardinality() != Cardinality::ANY || property.constraints().iter().all(|c| c.is_any()) {
            continue;
        }
        let mut same_path = Vec::new();
        let mut is_unbounded = true;
        for (j, member) in members.iter().enumerate() {
            match member {
                TripleExpr::Property(p, other) if j != i && p == path => {
                    same_path.push(other);
                    is_unbounded &= other.cardinality().max().is_none();
                },
                TripleExpr::Property(..) => {},
                group => is_unbounded &= !group.paths().contains(path),
            }
        }
        let is_rest = others(&same_path).is_some_and(|others| others.constraints() == property.constraints());
        if is_unbounded && !same_path.is_empty() && is_rest {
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
                return write!(f, "{path} {property}");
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
    use rudof_iri::IriS;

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
            let text = |(path, property): (Path, Property)| format!("{path} {}", property.cardinality());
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
            .filter_map(|path| Some(path.predicate()?.as_str()))
            .collect();
        assert_eq!(predicates, ["q", "s"]);
        let expressions: Vec<_> = shape.expressions().iter().map(ToString::to_string).collect();
        assert_eq!(
            expressions,
            ["(p nodekind(IRI) 1 ; (p nodekind(Literal) 1 | r nodekind(IRI) 1) 1) 1"]
        );
    }
}

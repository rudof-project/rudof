use crate::{
    Annotations, CoShaMoError, Facet, Obstacle, OrderedSet, Path, SetConstraint, Stem, TripleExpr, TripleTerm, Value,
};
use indexmap::IndexMap;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_iri::error::IriSError;
use rudof_rdf::rdf_core::term::literal::{BaseDirection, Lang};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// Common Shapes Model: a set of shapes by label.
#[derive(Clone, Debug, Default)]
pub struct CoShaMo {
    prefixmap: PrefixMap,
    shapes: IndexMap<ShapeLabel, Shape>,
    start: Option<ValueConstraint>,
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

    /// Sets what a node must satisfy if nobody says which shape it must have. It is usually a
    /// reference to a shape.
    #[must_use]
    pub fn with_start(mut self, start: Option<ValueConstraint>) -> Self {
        self.start = start;
        self
    }

    /// The `start` of ShEx. The other languages do not have it.
    pub fn start(&self) -> Option<&ValueConstraint> {
        self.start.as_ref()
    }

    /// The languages without a start shape can only ignore a reference to a shape.
    pub(crate) fn start_obstacle(&self) -> Option<Obstacle> {
        let is_inline = self
            .start()
            .is_some_and(|start| !matches!(start, ValueConstraint::Ref(_)));
        is_inline.then(|| Obstacle {
            shape: ShapeLabel::start(),
            reason: "a start shape without a label".to_owned(),
        })
    }

    /// The labels of the shapes that others extend.
    pub(crate) fn extended_shapes(&self) -> BTreeSet<&ShapeLabel> {
        fn visit<'a>(constraint: &'a ValueConstraint, labels: &mut BTreeSet<&'a ShapeLabel>) {
            match constraint {
                ValueConstraint::Shape(shape) => visit_shape(shape, labels),
                other => other.operands().into_iter().for_each(|c| visit(c, labels)),
            }
        }
        fn visit_shape<'a>(shape: &'a Shape, labels: &mut BTreeSet<&'a ShapeLabel>) {
            labels.extend(&shape.extends);
            visit(&shape.constraint, labels);
            let expressions = shape.expressions.iter().flat_map(TripleExpr::properties);
            let properties = shape
                .properties
                .values()
                .chain(expressions.map(|(_, property)| property));
            properties.for_each(|property| {
                visit(&property.value, labels);
                visit(&property.triple, labels);
            });
        }
        let mut labels = BTreeSet::new();
        self.shapes.values().for_each(|shape| visit_shape(shape, &mut labels));
        self.start.iter().for_each(|start| visit(start, &mut labels));
        labels
    }
}

/// The constraints on a focus node. By default, a shape is open: it says nothing about other
/// predicates.
///
/// The annotations and the order of the properties are not part of the equality, because they are
/// not constraints.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    properties: IndexMap<Path, Property>,
    #[serde(skip_serializing_if = "OrderedSet::is_empty")]
    expressions: OrderedSet<TripleExpr>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    closed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    closed_non_asserted: bool,
    #[serde(skip_serializing_if = "ValueConstraint::is_any")]
    constraint: ValueConstraint,
    #[serde(skip_serializing_if = "OrderedSet::is_empty")]
    target_classes: OrderedSet<IriS>,
    #[serde(skip_serializing_if = "OrderedSet::is_empty")]
    extends: OrderedSet<ShapeLabel>,
    #[serde(skip_serializing_if = "Annotations::is_empty")]
    annotations: Annotations,
    /// See [`Self::conjuncts`]. Empty if the shape does not join others.
    #[serde(skip)]
    joined: Vec<Shape>,
    /// See [`Self::order`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    order: Vec<Path>,
    /// See [`Self::position`].
    #[serde(skip)]
    position: Option<usize>,
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the constraints on a path, and returns the ones that they replace, if any.
    pub fn add_property(&mut self, path: impl Into<Path>, property: Property) -> Option<Property> {
        self.joined.clear();
        let path = path.into();
        self.add_to_order([path.clone()]);
        self.properties.insert(path, property)
    }

    /// The paths in the order of the source. It is empty if the source has no order, as a SHACL
    /// shape without `sh:order`.
    pub fn order(&self) -> &[Path] {
        &self.order
    }

    /// How many conjuncts of [`Self::constraint`] are before the properties. By default, all.
    pub(crate) fn position(&self) -> usize {
        let count = self.constraint.conjuncts().len();
        self.position.map_or(count, |position| position.min(count))
    }

    pub(crate) fn with_position(mut self, position: usize) -> Self {
        self.position = Some(position);
        self
    }

    /// Forgets the order.
    #[must_use]
    pub fn without_order(mut self) -> Self {
        self.order.clear();
        self
    }

    /// The properties and the triple expressions together, in their [order](Self::order). The
    /// properties are [`TripleExpr::Property`].
    pub fn members(&self) -> Vec<TripleExpr> {
        let properties = self.properties.iter();
        let mut members: Vec<_> = properties
            .map(|(path, property)| TripleExpr::Property(path.clone(), property.clone()))
            .chain(self.expressions.iter().cloned())
            .collect();
        let position = |path: &Path| self.order.iter().position(|p| p == path);
        members.sort_by_cached_key(|member| {
            let positions = member.properties().into_iter().filter_map(|(path, _)| position(path));
            positions.min().unwrap_or(self.order.len())
        });
        members
    }

    fn add_to_order(&mut self, paths: impl IntoIterator<Item = Path>) {
        for path in paths {
            if !self.order.contains(&path) {
                self.order.push(path);
            }
        }
    }

    /// The open shapes that this one joins, as the source wrote them. For example, there are two in
    /// `{ :p . } AND { :q . }`. It is the shape itself if it does not join others.
    ///
    /// They are only for a diagram. They are not part of the equality, and `to_yaml` does not write
    /// them.
    pub fn conjuncts(&self) -> Vec<&Shape> {
        if self.joined.is_empty() {
            vec![self]
        } else {
            self.joined.iter().collect()
        }
    }

    /// The properties by path. The order is kept, but it is not part of the equality.
    pub fn properties(&self) -> &IndexMap<Path, Property> {
        &self.properties
    }

    /// Adds a triple expression. The other constraints of the shape still apply to its triples: an
    /// expression is additive inside, and conjunctive with the rest of the shape.
    ///
    /// The parts of the expression that are one constraint on a predicate go to
    /// [`Self::properties`].
    pub fn add_triple_expr(&mut self, expression: TripleExpr) {
        self.joined.clear();
        self.add_to_order(expression.properties().into_iter().map(|(path, _)| path.clone()));
        for part in expression.independent_parts() {
            match part {
                TripleExpr::Property(path, property) => self.and_property(path, property),
                TripleExpr::EachOf(members, _) if members.is_empty() => {},
                group => _ = self.expressions.insert(group),
            }
        }
    }

    /// The triple expressions that are not the constraint of one predicate. A node must have the
    /// triples of each of them.
    pub fn expressions(&self) -> &OrderedSet<TripleExpr> {
        &self.expressions
    }

    /// All the properties as a list, for a diagram or a table. A property of a triple expression has
    /// the lowest and the highest number of values that it can have. A path can be in several
    /// properties. The list does not have the values that the shape only accepts as extra ones.
    pub fn property_ranges(&self) -> Vec<(Path, Property)> {
        let mut properties = Vec::new();
        let members = self.members().into_iter();
        members.for_each(|member| match member {
            TripleExpr::Property(path, property) => properties.push((path, property)),
            group => group.collect_ranges(Cardinality::ONE, &mut properties),
        });
        properties
    }

    /// The properties, and the ones inside the triple expressions.
    pub(crate) fn triple_properties(&self) -> impl Iterator<Item = (&Path, &Property)> {
        let expressions = self.expressions.iter().flat_map(TripleExpr::properties);
        self.properties.iter().chain(expressions)
    }

    fn and_property(&mut self, path: Path, property: Property) {
        let property = match self.properties.get(&path) {
            Some(previous) => previous.clone().and(property),
            None => property,
        };
        self.properties.insert(path, property);
    }

    #[must_use]
    pub fn with_closed(mut self, closed: bool) -> Self {
        self.closed = closed;
        self.joined.clear();
        self
    }

    #[must_use]
    pub fn with_constraint(mut self, constraint: ValueConstraint) -> Self {
        self.constraint = constraint;
        self
    }

    /// What the focus node itself must satisfy, apart from the properties. The conversions to
    /// CoShaMo only leave here what the rest of the shape cannot represent.
    pub fn constraint(&self) -> &ValueConstraint {
        &self.constraint
    }

    /// If true, the outgoing triples of a focus node only have the predicates in [`Self::properties`] and
    /// [`Self::expressions`]. The predicates inside a property path do not count, as in SHACL.
    pub fn closed(&self) -> bool {
        self.closed
    }

    #[must_use]
    pub fn with_closed_non_asserted(mut self, closed: bool) -> Self {
        self.closed_non_asserted = closed;
        self.joined.clear();
        self
    }

    /// Same as [`Self::closed`], but for the [non-asserted](crate::NonAsserted) triples. The two
    /// are independent: a closed shape permits any non-asserted triple.
    pub fn closed_non_asserted(&self) -> bool {
        self.closed_non_asserted
    }

    pub(crate) fn is_closed_for_some_triples(&self) -> bool {
        self.closed || self.closed_non_asserted
    }

    #[must_use]
    pub fn with_target_classes(mut self, classes: impl IntoIterator<Item = IriS>) -> Self {
        self.target_classes = classes.into_iter().collect();
        self
    }

    /// The classes whose instances are validated with this shape. They do not change which nodes
    /// conform to it.
    pub fn target_classes(&self) -> &OrderedSet<IriS> {
        &self.target_classes
    }

    #[must_use]
    pub fn with_extends(mut self, labels: impl IntoIterator<Item = ShapeLabel>) -> Self {
        self.extends = labels.into_iter().collect();
        self
    }

    /// The shapes that this one extends, as `EXTENDS` in ShEx. A triple of the focus node matches
    /// this shape or one of these, but not several.
    pub fn extends(&self) -> &OrderedSet<ShapeLabel> {
        &self.extends
    }

    #[must_use]
    pub fn with_annotations(mut self, annotations: Annotations) -> Self {
        self.annotations = annotations;
        self
    }

    pub fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    /// An open shape without `extends` is the conjunction of its properties.
    fn can_be_merged(&self) -> bool {
        !self.is_closed_for_some_triples() && self.extends.is_empty()
    }

    /// Changes the [order](Self::order): first `paths`, and then the others.
    pub fn sort_properties(&mut self, paths: &[Path]) {
        let previous = std::mem::take(&mut self.order);
        self.add_to_order(paths.iter().cloned().chain(previous));
        let order = &self.order;
        let position = |path: &Path| order.iter().position(|p| p == path).unwrap_or(order.len());
        self.properties.sort_by_cached_key(|path, _| position(path));
    }
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Shape {}

/// The order of the properties is not part of the equality, so it is not part of the order either.
impl Ord for Shape {
    fn cmp(&self, other: &Self) -> Ordering {
        fn key(shape: &Shape) -> impl Ord {
            let properties: BTreeMap<_, _> = shape.properties.iter().collect();
            (
                properties,
                &shape.expressions,
                shape.closed,
                shape.closed_non_asserted,
                &shape.constraint,
                &shape.target_classes,
                &shape.extends,
            )
        }
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for Shape {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The shape in its simplest form, without its target classes and its annotations: a constraint has
/// neither.
impl From<Shape> for ValueConstraint {
    fn from(shape: Shape) -> Self {
        let Shape {
            properties,
            expressions,
            closed,
            closed_non_asserted,
            constraint,
            extends,
            joined,
            order,
            position,
            ..
        } = shape;
        let host = Shape {
            properties,
            expressions,
            closed,
            closed_non_asserted,
            extends,
            joined,
            order,
            ..Shape::default()
        };
        let mut conjuncts: Vec<_> = constraint.conjuncts().into_iter().cloned().collect();
        conjuncts.insert(
            position.unwrap_or(conjuncts.len()).min(conjuncts.len()),
            ValueConstraint::Shape(Box::new(host)),
        );
        ValueConstraint::and(conjuncts)
    }
}

impl From<ValueConstraint> for Shape {
    fn from(constraint: ValueConstraint) -> Self {
        let constraint = ValueConstraint::and([constraint]);
        let shapes = constraint.conjuncts().into_iter().filter_map(|c| match c {
            ValueConstraint::Shape(shape) => Some(shape),
            _ => None,
        });
        // A closed shape cannot be merged with the others
        // The result does not depend on the order of the conjuncts
        let Some(host) = shapes
            .max_by_key(|s| (s.is_closed_for_some_triples(), !s.extends.is_empty(), *s))
            .cloned()
        else {
            return Shape::new().with_constraint(constraint);
        };
        let host = ValueConstraint::Shape(host);
        let position = constraint.conjuncts().into_iter().position(|c| *c == host);
        let rest = constraint.conjuncts().into_iter().filter(|c| **c != host).cloned();
        let rest = ValueConstraint::and(rest);
        match host {
            ValueConstraint::Shape(host) => {
                let mut host = host.with_constraint(rest);
                host.position = position;
                host
            },
            _ => Shape::new().with_constraint(rest),
        }
    }
}

/// How many values a path has, and the constraints that they satisfy.
///
/// The annotations are not part of the equality, because they are not constraints.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Property {
    value: ValueConstraint,
    cardinality: Cardinality,
    #[serde(default, skip_serializing_if = "ValueConstraint::is_any")]
    triple: ValueConstraint,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    set_constraints: BTreeSet<SetConstraint>,
    #[serde(default, skip_serializing_if = "Annotations::is_empty")]
    annotations: Annotations,
}

impl Ord for Property {
    fn cmp(&self, other: &Self) -> Ordering {
        fn key(property: &Property) -> impl Ord {
            (
                &property.value,
                property.cardinality,
                &property.triple,
                &property.set_constraints,
            )
        }
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for Property {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Property {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Property {}

impl Property {
    pub fn new(value: ValueConstraint, cardinality: Cardinality) -> Self {
        Property {
            value,
            cardinality,
            triple: ValueConstraint::Any,
            set_constraints: BTreeSet::new(),
            annotations: Annotations::default(),
        }
    }

    #[must_use]
    pub fn with_annotations(mut self, annotations: Annotations) -> Self {
        self.annotations = annotations;
        self
    }

    pub fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    /// Replaces the constraints on all the values together. Only the properties of a
    /// [`Shape`] can have them, not the ones of a [`TripleExpr`].
    #[must_use]
    pub fn with_set_constraints(mut self, constraints: impl IntoIterator<Item = SetConstraint>) -> Self {
        self.set_constraints = constraints.into_iter().collect();
        self
    }

    /// The constraints on all the values together, such as `uniqueLang`.
    pub fn set_constraints(&self) -> &BTreeSet<SetConstraint> {
        &self.set_constraints
    }

    #[must_use]
    pub(crate) fn with_cardinality(mut self, cardinality: Cardinality) -> Self {
        self.cardinality = cardinality;
        self
    }

    pub fn value(&self) -> &ValueConstraint {
        &self.value
    }

    pub fn cardinality(&self) -> Cardinality {
        self.cardinality
    }

    #[must_use]
    pub fn with_triple(mut self, triple: ValueConstraint) -> Self {
        self.triple = triple;
        self
    }

    /// What the triple term of each triple must satisfy. It is usually about its reifiers: see
    /// [`Self::reifiers`]. The path must be a predicate or its inverse, or
    /// [non-asserted](crate::NonAsserted), because other paths have no triple.
    pub fn triple(&self) -> &ValueConstraint {
        &self.triple
    }

    /// The constraints on each value: [`Self::value`] and [`Self::triple`].
    pub(crate) fn constraints(&self) -> [&ValueConstraint; 2] {
        [&self.value, &self.triple]
    }

    /// The property that satisfies both properties.
    #[must_use]
    pub fn and(mut self, other: Property) -> Property {
        self.annotations.extend(other.annotations);
        self.set_constraints.extend(other.set_constraints);
        let (c1, c2) = (self.cardinality, other.cardinality);
        let max = match (c1.max, c2.max) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Property {
            value: ValueConstraint::and([self.value, other.value]),
            cardinality: Cardinality::new(c1.min.max(c2.min), max),
            triple: ValueConstraint::and([self.triple, other.triple]),
            set_constraints: self.set_constraints,
            annotations: self.annotations,
        }
    }
}

impl Display for Property {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.value, self.cardinality)?;
        match self.reifiers() {
            Some(blocks) => blocks
                .iter()
                .try_for_each(|block| write!(f, " {{| {} |}} {}", block.reifier, block.cardinality))?,
            None => write!(f, " with a triple term {}", self.triple)?,
        }
        let mut constraints = self.set_constraints.iter();
        constraints.try_for_each(|constraint| write!(f, " {constraint}"))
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
    /// One of the values. No value satisfies an empty set.
    Values(OrderedSet<Value>),
    Stem(Stem),
    /// A string in exactly this language: `en` does not include `en-US`. SHACL does not have it.
    Language(Lang),
    /// A string with exactly this base direction.
    Direction(BaseDirection),
    Facet(Facet),
    /// A triple term. `ValueConstraint::from` builds it from a [`TripleTerm`].
    TripleTerm(Box<TripleTerm>),
    /// All the constraints. [`ValueConstraint::and`] builds it.
    And(OrderedSet<ValueConstraint>),
    /// At least one of the constraints. [`ValueConstraint::or`] builds it.
    Or(OrderedSet<ValueConstraint>),
    /// [`ValueConstraint::negate`] builds it.
    Not(Box<ValueConstraint>),
    /// A shape without a label. `ValueConstraint::from` builds it from a [`Shape`].
    Shape(Box<Shape>),
}

impl ValueConstraint {
    /// The conjunction of some constraints, in its simplest form.
    pub fn and(constraints: impl IntoIterator<Item = ValueConstraint>) -> Self {
        let constraints: Vec<_> = constraints.into_iter().collect();
        // The constraints with the position of their first operand
        let mut conjuncts: BTreeMap<ValueConstraint, usize> = BTreeMap::new();
        let (mut values_position, mut facets_position, mut shape_position) = (None, None, None);
        let mut common_values: Option<OrderedSet<Value>> = None;
        let mut facets: BTreeSet<Facet> = BTreeSet::new();
        let mut open_shape = Shape::new();
        let mut joined = Vec::new();
        for (position, conjunct) in constraints.iter().flat_map(Self::conjuncts).enumerate() {
            match conjunct {
                // A node conforms to several open shapes if it conforms to all their properties
                ValueConstraint::Shape(shape) if shape.can_be_merged() => {
                    if **shape != Shape::new() {
                        joined.push(shape);
                        shape_position.get_or_insert(position);
                    }
                    open_shape.add_to_order(shape.order.iter().cloned());
                    for (predicate, property) in &shape.properties {
                        open_shape.and_property(predicate.clone(), property.clone());
                    }
                    open_shape.expressions.extend(shape.expressions.iter().cloned());
                },
                ValueConstraint::Values(values) => {
                    values_position.get_or_insert(position);
                    common_values = Some(match common_values {
                        Some(mut common) => {
                            common.retain(|value| values.contains(value));
                            common
                        },
                        None => values.clone(),
                    });
                },
                ValueConstraint::Facet(facet) => {
                    facets_position.get_or_insert(position);
                    let mut strictest = facet.clone();
                    facets.retain(|facet| match facet.and(&strictest) {
                        Some(facet) => {
                            strictest = facet;
                            false
                        },
                        None => true,
                    });
                    facets.insert(strictest);
                },
                other => _ = conjuncts.entry(other.clone()).or_insert(position),
            }
        }
        if facets.iter().any(Facet::is_string_facet) {
            // No blank node satisfies the facet
            conjuncts.remove(&ValueConstraint::Not(Box::new(ValueConstraint::NodeKind(
                NodeKind::BNode,
            ))));
        }
        let positions = std::iter::repeat(facets_position.unwrap_or_default());
        conjuncts.extend(facets.into_iter().map(ValueConstraint::Facet).zip(positions));
        conjuncts.extend(common_values.map(ValueConstraint::Values).zip(values_position));
        if let [shape] = joined.as_slice() {
            open_shape.joined.clone_from(&shape.joined);
        }
        if open_shape != Shape::new() {
            conjuncts.insert(
                ValueConstraint::Shape(Box::new(open_shape)),
                shape_position.unwrap_or_default(),
            );
        }
        let mut conjuncts: Vec<_> = conjuncts.into_iter().collect();
        conjuncts.sort_by_key(|(_, position)| *position);
        let mut conjuncts = conjuncts.into_iter().map(|(conjunct, _)| conjunct);
        if conjuncts.len() > 1 {
            ValueConstraint::And(conjuncts.collect())
        } else {
            conjuncts.next().unwrap_or_default()
        }
    }

    /// Same as [`Self::and`], but the result remembers its open shapes. See [`Shape::conjuncts`].
    pub fn and_as_written(constraints: impl IntoIterator<Item = ValueConstraint>) -> Self {
        let constraints: Vec<_> = constraints.into_iter().collect();
        let mut joined: Vec<Shape> = Vec::new();
        for conjunct in constraints.iter().flat_map(Self::conjuncts) {
            match conjunct {
                ValueConstraint::Shape(shape) if shape.can_be_merged() => {
                    for shape in shape.conjuncts() {
                        if !joined.contains(shape) {
                            joined.push(shape.clone());
                        }
                    }
                },
                _ => {},
            }
        }
        let result = Self::and(constraints);
        if joined.len() < 2 {
            return result;
        }
        let remember = |constraint: ValueConstraint| match constraint {
            ValueConstraint::Shape(mut shape) if shape.can_be_merged() => {
                shape.joined.clone_from(&joined);
                ValueConstraint::Shape(shape)
            },
            other => other,
        };
        match result {
            ValueConstraint::And(constraints) => ValueConstraint::And(constraints.into_iter().map(remember).collect()),
            other => remember(other),
        }
    }

    /// The disjunction of some constraints, in its simplest form.
    pub fn or(constraints: impl IntoIterator<Item = ValueConstraint>) -> Self {
        let mut disjuncts = OrderedSet::new();
        for constraint in constraints {
            match constraint {
                ValueConstraint::Any => return ValueConstraint::Any,
                ValueConstraint::Or(constraints) => disjuncts.extend(constraints),
                constraint if constraint == Self::none() => {},
                constraint => _ = disjuncts.insert(constraint),
            }
        }
        let is_negated = |c: &ValueConstraint| match c {
            ValueConstraint::Not(constraint) => match &**constraint {
                ValueConstraint::Or(constraints) => constraints.is_subset(&disjuncts),
                constraint => disjuncts.contains(constraint),
            },
            _ => false,
        };
        if disjuncts.iter().any(is_negated) {
            ValueConstraint::Any
        } else if disjuncts.len() > 1 {
            ValueConstraint::Or(disjuncts)
        } else {
            disjuncts.into_iter().next().unwrap_or_else(Self::none)
        }
    }

    /// The negation of the constraint, in its simplest form.
    #[must_use]
    pub fn negate(self) -> Self {
        match self {
            ValueConstraint::Any => Self::none(),
            ValueConstraint::Not(constraint) => *constraint,
            constraint if constraint == Self::none() => ValueConstraint::Any,
            constraint => ValueConstraint::Not(Box::new(constraint)),
        }
    }

    /// The constraint that no value satisfies.
    fn none() -> Self {
        ValueConstraint::Values(OrderedSet::new())
    }

    /// True if every value satisfies the constraint.
    pub fn is_any(&self) -> bool {
        *self == ValueConstraint::Any
    }

    /// The constraints inside this one, except the ones of a [`Shape`].
    pub(crate) fn operands(&self) -> Vec<&ValueConstraint> {
        match self {
            ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => constraints.iter().collect(),
            ValueConstraint::Not(constraint) => vec![constraint],
            ValueConstraint::TripleTerm(triple_term) => triple_term.parts().to_vec(),
            _ => Vec::new(),
        }
    }

    /// The constraints that a value must satisfy. None of them is `Any` or `And`, and
    /// [`ValueConstraint::and`] leaves at most one `Values` and one open `Shape`.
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
            ValueConstraint::Values(values) => {
                write!(f, "[")?;
                values.iter().try_for_each(|value| write!(f, " {value}"))?;
                write!(f, " ]")
            },
            ValueConstraint::Stem(stem) => write!(f, "{stem}"),
            ValueConstraint::Language(lang) => write!(f, "[ @{lang} ]"),
            ValueConstraint::Direction(direction) => write!(f, "[ @--{direction} ]"),
            ValueConstraint::Facet(facet) => write!(f, "{facet}"),
            ValueConstraint::TripleTerm(triple_term) => write!(f, "{triple_term}"),
            ValueConstraint::And(constraints) => {
                let constraints = constraints.iter().map(|c| match c {
                    ValueConstraint::Or(_) => format!("({c})"),
                    _ => c.to_string(),
                });
                f.write_str(&constraints.collect::<Vec<_>>().join(" AND "))
            },
            ValueConstraint::Or(constraints) => {
                let constraints: Vec<_> = constraints.iter().map(ToString::to_string).collect();
                f.write_str(&constraints.join(" OR "))
            },
            ValueConstraint::Not(constraint) => match **constraint {
                ValueConstraint::And(_) | ValueConstraint::Or(_) => write!(f, "NOT ({constraint})"),
                _ => write!(f, "NOT {constraint}"),
            },
            ValueConstraint::Shape(shape) => {
                match (shape.closed, shape.closed_non_asserted) {
                    (false, false) => {},
                    (true, false) => write!(f, "CLOSED ")?,
                    (false, true) => write!(f, "CLOSED NONASSERTED ")?,
                    (true, true) => write!(f, "CLOSED ALL ")?,
                }
                for label in &shape.extends {
                    write!(f, "EXTENDS @{label} ")?;
                }
                let properties = shape.members().into_iter().map(|member| member.to_string());
                write!(f, "{{ {} }}", properties.collect::<Vec<_>>().join(" ; "))?;
                if shape.constraint.is_any() {
                    Ok(())
                } else {
                    write!(f, " AND ({})", shape.constraint)
                }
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
    /// A triple term. The other node kinds do not accept it.
    TripleTerm,
}

impl NodeKind {
    const ALL: [NodeKind; 7] = [
        NodeKind::Iri,
        NodeKind::BNode,
        NodeKind::Literal,
        NodeKind::NonLiteral,
        NodeKind::BNodeOrLiteral,
        NodeKind::IriOrLiteral,
        NodeKind::TripleTerm,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Iri => "IRI",
            NodeKind::BNode => "BNode",
            NodeKind::Literal => "Literal",
            NodeKind::NonLiteral => "NonLiteral",
            NodeKind::BNodeOrLiteral => "BNodeOrLiteral",
            NodeKind::IriOrLiteral => "IRIOrLiteral",
            NodeKind::TripleTerm => "TripleTerm",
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

impl ShapeLabel {
    /// The name of the start shape in the messages, if it has no label.
    pub(crate) fn start() -> Self {
        ShapeLabel::BNode("start".to_owned())
    }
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

    /// Any number of values.
    pub const ANY: Cardinality = Cardinality { min: 0, max: None };

    /// The total of two numbers of values.
    pub(crate) fn plus(self, other: Cardinality) -> Self {
        let max = self.max.zip(other.max).map(|(a, b)| a.saturating_add(b));
        Cardinality::new(self.min.saturating_add(other.min), max)
    }

    /// The number of values of a group that is repeated. `None` if it is not a range, for example
    /// if there are two values in each repetition.
    pub(crate) fn times(self, repetitions: Cardinality) -> Option<Self> {
        let (min, max) = (u64::from(self.min), self.max.map(u64::from));
        if repetitions.max != Some(repetitions.min) {
            // The values of the first repetitions and the ones with one more must have no gap
            let first = u64::from(repetitions.min);
            let end = if first == 0 {
                Some(0)
            } else {
                max.map(|max| first * max)
            };
            if end.is_some_and(|end| (first + 1) * min > end + 1) {
                return None;
            }
        }
        let max = match (max, repetitions.max) {
            (Some(0), _) | (_, Some(0)) => Some(0),
            (Some(max), Some(repetitions)) => Some(u32::try_from(max * u64::from(repetitions)).ok()?),
            _ => None,
        };
        Some(Cardinality::new(self.min.checked_mul(repetitions.min)?, max))
    }

    pub(crate) fn includes(self, other: Cardinality) -> bool {
        let max = match (self.max, other.max) {
            (Some(a), Some(b)) => b <= a,
            (a, _) => a.is_none(),
        };
        self.min <= other.min && max
    }

    /// `None` if there is a gap between both ranges.
    pub(crate) fn union(self, other: Cardinality) -> Option<Self> {
        let (first, second) = if self.min <= other.min {
            (self, other)
        } else {
            (other, self)
        };
        if first.max.is_some_and(|max| max.saturating_add(1) < second.min) {
            return None;
        }
        let max = first.max.zip(second.max).map(|(a, b)| a.max(b));
        Some(Cardinality::new(first.min, max))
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
    use crate::Literal;

    #[test]
    fn cardinality_round_trip() {
        for s in ["0", "1", "0..1", "2..5", "0..*", "2..*"] {
            assert_eq!(s.parse::<Cardinality>().unwrap().to_string(), s);
        }
        assert_eq!("1..1".parse::<Cardinality>().unwrap(), Cardinality::ONE);
    }

    #[test]
    fn repeated_cardinalities() {
        let c = |s: &str| s.parse::<Cardinality>().unwrap();
        for (own, repetitions, expected) in [
            ("1", "0..*", Some("0..*")),
            ("2", "3", Some("6")),
            ("2", "0..1", None),
            ("2", "2..3", None),
            ("2..3", "0..2", None),
            ("2..3", "1..2", Some("2..6")),
            ("0..1", "2..5", Some("0..5")),
            ("1..*", "0..1", Some("0..*")),
            ("2..*", "0..1", None),
            ("2..*", "1..*", Some("2..*")),
            ("0", "0..*", Some("0")),
            ("1..*", "0", Some("0")),
        ] {
            assert_eq!(c(own).times(c(repetitions)), expected.map(c), "{own} x {repetitions}");
        }
        assert_eq!(c("0..1").union(c("2..*")), Some(c("0..*")));
        assert_eq!(c("3").union(c("0..1")), None);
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
        assert_eq!(both.to_string(), "@_:s AND nodekind(IRI)");
        assert_eq!(both, ValueConstraint::and([both.clone(), iri.clone()]));
        assert_eq!(iri, ValueConstraint::and([iri.clone(), ValueConstraint::Any]));
        assert_eq!(ValueConstraint::and([]), ValueConstraint::Any);
    }

    #[test]
    fn and_intersects_value_sets() {
        let values = |values: &[&str]| {
            let values = values.iter().map(|v| Value::Literal(Literal::string(*v)));
            ValueConstraint::Values(values.collect())
        };
        let iri = ValueConstraint::NodeKind(NodeKind::Iri);
        let both = ValueConstraint::and([values(&["c", "a", "b"]), iri.clone(), values(&["b", "d", "c"])]);
        assert_eq!(both, ValueConstraint::and([values(&["b", "c"]), iri]));
        assert_eq!(both.to_string(), "[ \"c\" \"b\" ] AND nodekind(IRI)");
        assert_eq!(ValueConstraint::and([values(&["a"]), values(&["b"])]), values(&[]));
    }

    #[test]
    fn and_of_properties_intersects_cardinalities() {
        let property = |min, max| Property::new(ValueConstraint::Any, Cardinality::new(min, max));
        assert_eq!(property(1, None).and(property(0, Some(3))), property(1, Some(3)));
        assert_eq!(property(0, Some(2)).and(property(0, Some(3))), property(0, Some(2)));
        assert_eq!(property(1, None).and(property(2, None)), property(2, None));
    }

    fn shape(predicate: &str, closed: bool) -> ValueConstraint {
        let mut shape = Shape::new().with_closed(closed);
        shape.add_property(IriS::new_unchecked(predicate), Property::default());
        shape.into()
    }

    #[test]
    fn or_and_negate_are_simplified() {
        let iri = ValueConstraint::NodeKind(NodeKind::Iri);
        let literal = ValueConstraint::NodeKind(NodeKind::Literal);
        let reference = ValueConstraint::Ref(ShapeLabel::BNode("s".to_owned()));
        let either = ValueConstraint::or([literal.clone(), iri.clone()]);
        assert_eq!(either.to_string(), "nodekind(Literal) OR nodekind(IRI)");
        assert_eq!(either, ValueConstraint::or([either.clone(), iri.clone()]));
        assert_eq!(iri, ValueConstraint::or([iri.clone(), iri.clone()]));
        assert_eq!(
            ValueConstraint::Any,
            ValueConstraint::or([iri.clone(), ValueConstraint::Any])
        );

        let everything = ValueConstraint::or([iri.clone(), literal.clone(), iri.clone().negate()]);
        assert_eq!(everything, ValueConstraint::Any);
        let neither = ValueConstraint::or([iri.clone(), literal.clone()]).negate();
        assert_eq!(
            ValueConstraint::or([neither, iri.clone(), literal.clone()]),
            ValueConstraint::Any
        );

        let nothing = ValueConstraint::Any.negate();
        assert_eq!(nothing, ValueConstraint::or([]));
        assert_eq!(iri, ValueConstraint::or([iri.clone(), nothing.clone()]));
        assert_eq!(nothing.negate(), ValueConstraint::Any);
        assert_eq!(either.clone().negate().negate(), either);
        assert_eq!(
            ValueConstraint::and([either.clone().negate(), either, reference]).to_string(),
            "NOT (nodekind(Literal) OR nodekind(IRI)) AND (nodekind(Literal) OR nodekind(IRI)) AND @_:s"
        );
    }

    #[test]
    fn and_merges_open_shapes() {
        let (p, q) = ("http://e.org/p", "http://e.org/q");
        let both = Shape::from(ValueConstraint::and([shape(p, false), shape(q, false)]));
        assert_eq!(both.properties().len(), 2);
        assert!(both.constraint().is_any());
        assert_eq!(ValueConstraint::from(Shape::new()), ValueConstraint::Any);

        // The predicate q is not valid in the closed shape
        let both = Shape::from(ValueConstraint::and([shape(q, false), shape(p, true)]));
        assert!(both.closed());
        assert_eq!(both.properties().len(), 1);
        assert_eq!(*both.constraint(), shape(q, false));
        assert_eq!(Shape::from(ValueConstraint::from(both.clone())), both);
        assert_eq!(
            ValueConstraint::from(both).to_string(),
            "{ http://e.org/q _ 1 } AND CLOSED { http://e.org/p _ 1 }"
        );
    }

    #[test]
    fn duplicated_shapes_are_rejected() {
        let label = ShapeLabel::BNode("s".to_owned());
        let mut coshamo = CoShaMo::new();
        coshamo.add_shape(label.clone(), Shape::new()).unwrap();
        assert!(coshamo.add_shape(label, Shape::new()).is_err());
    }
}

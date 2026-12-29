use crate::ComparatorError;
use coshamo::{Cardinality, Path, Property, SetConstraint, Shape, TripleExpr, ValueConstraint};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Display,
};

// Shapes Comparison: Captures the results of comparing two shapes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaCo {
    equal_properties: HashMap<Path, EqualProperty>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    different_cardinalities: HashMap<Path, EqualProperty>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    different_constraints: HashMap<Path, EqualProperty>,
    properties1: HashMap<Path, DiffProperty>,
    properties2: HashMap<Path, DiffProperty>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    equal_expressions: BTreeSet<TripleExpr>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    expressions1: BTreeSet<TripleExpr>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    expressions2: BTreeSet<TripleExpr>,
}

impl ShaCo {
    pub fn new() -> Self {
        ShaCo {
            equal_properties: HashMap::new(),
            different_cardinalities: HashMap::new(),
            different_constraints: HashMap::new(),
            properties1: HashMap::new(),
            properties2: HashMap::new(),
            equal_expressions: BTreeSet::new(),
            expressions1: BTreeSet::new(),
            expressions2: BTreeSet::new(),
        }
    }

    /// Compares the properties of two shapes. It pairs them by path. A property of both shapes is in
    /// `equal_properties` if its cardinalities and its value constraints are equal. If not, it is in
    /// `different_cardinalities`, in `different_constraints`, or in both. The triple expressions are
    /// only equal if all their parts are.
    pub fn compare(shape1: &Shape, shape2: &Shape) -> Self {
        let mut shaco = ShaCo::new();
        for (path, property1) in shape1.properties() {
            let description1 = ValueDescription::new(path, property1);
            match shape2.properties().get(path) {
                Some(property2) => {
                    let description2 = ValueDescription::new(path, property2);
                    if property1 == property2 {
                        shaco.add_equals_property(path.clone(), description1, description2);
                        continue;
                    }
                    if property1.value() != property2.value()
                        || property1.triple() != property2.triple()
                        || property1.set_constraints() != property2.set_constraints()
                    {
                        shaco.add_different_constraint(path.clone(), description1.clone(), description2.clone());
                    }
                    if property1.cardinality() != property2.cardinality() {
                        shaco.add_different_cardinality(path.clone(), description1, description2);
                    }
                },
                None => shaco.add_diff_property1(path.clone(), description1),
            }
        }
        for (path, property2) in shape2.properties() {
            if !shape1.properties().contains_key(path) {
                shaco.add_diff_property2(path.clone(), ValueDescription::new(path, property2));
            }
        }
        let (expressions1, expressions2) = (shape1.expressions(), shape2.expressions());
        let (common, only1): (BTreeSet<_>, BTreeSet<_>) =
            expressions1.iter().cloned().partition(|e| expressions2.contains(e));
        shaco.expressions1 = only1;
        shaco.expressions2 = expressions2.iter().filter(|e| !common.contains(e)).cloned().collect();
        shaco.equal_expressions = common;
        shaco
    }

    pub fn add_equals_property(&mut self, path: Path, descr1: ValueDescription, descr2: ValueDescription) {
        self.equal_properties.insert(path, EqualProperty::new(descr1, descr2));
    }

    pub fn add_different_cardinality(&mut self, path: Path, descr1: ValueDescription, descr2: ValueDescription) {
        self.different_cardinalities
            .insert(path, EqualProperty::new(descr1, descr2));
    }

    pub fn add_different_constraint(&mut self, path: Path, descr1: ValueDescription, descr2: ValueDescription) {
        self.different_constraints
            .insert(path, EqualProperty::new(descr1, descr2));
    }

    pub fn add_diff_property1(&mut self, path: Path, descr: ValueDescription) {
        self.properties1.insert(path, DiffProperty::new(descr));
    }

    pub fn add_diff_property2(&mut self, path: Path, descr: ValueDescription) {
        self.properties2.insert(path, DiffProperty::new(descr));
    }

    pub fn as_json(&self) -> Result<String, ComparatorError> {
        serde_json::to_string_pretty(self)
            .map_err(|e| ComparatorError::JsonSerializationError { error: format!("{e}") })
    }
}

impl Default for ShaCo {
    fn default() -> Self {
        Self::new()
    }
}

/// A property of a shape, as the result of a comparison shows it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueDescription {
    iri_ref: Path,
    #[serde(default, skip_serializing_if = "is_any")]
    value_constraint: ValueConstraint,
    #[serde(default)]
    cardinality: Cardinality,
    /// The constraint on the triple term of each triple, such as the one on its reifiers.
    #[serde(default, skip_serializing_if = "is_any")]
    triple: ValueConstraint,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    set_constraints: BTreeSet<SetConstraint>,
}

fn is_any(value: &ValueConstraint) -> bool {
    *value == ValueConstraint::Any
}

impl ValueDescription {
    pub fn new(path: &Path, property: &Property) -> Self {
        ValueDescription {
            iri_ref: path.clone(),
            value_constraint: property.value().clone(),
            cardinality: property.cardinality(),
            triple: property.triple().clone(),
            set_constraints: property.set_constraints().clone(),
        }
    }
}

impl Display for ValueDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "  - value: {}", self.iri_ref)?;
        writeln!(f, "  - datatype: {}", self.value_constraint)?;
        writeln!(f, "  - cardinality: {}", self.cardinality)?;
        if !is_any(&self.triple) {
            writeln!(f, "  - triple: {}", self.triple)?;
        }
        let mut constraints = self.set_constraints.iter();
        constraints.try_for_each(|constraint| writeln!(f, "  - {constraint}"))
    }
}

/// A property of both shapes, as each one describes it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqualProperty {
    #[serde(skip_serializing_if = "Option::is_none")]
    description1: Option<ValueDescription>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description2: Option<ValueDescription>,
}

impl EqualProperty {
    pub fn new(descr1: ValueDescription, descr2: ValueDescription) -> Self {
        EqualProperty {
            description1: Some(descr1),
            description2: Some(descr2),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffProperty {
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<ValueDescription>,
}

impl DiffProperty {
    pub fn new(descr: ValueDescription) -> Self {
        DiffProperty {
            description: Some(descr.clone()),
        }
    }
}

impl Display for ShaCo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Shapes Comparison:")?;
        if !self.equal_properties.is_empty() {
            writeln!(f, " Equal properties:")?;
            for (property, equals) in self.equal_properties.iter() {
                writeln!(f, "  - {property}: {equals}")?;
            }
        }
        for (title, properties) in [
            (
                "Properties with different cardinalities:",
                &self.different_cardinalities,
            ),
            (
                "Properties with different value constraints:",
                &self.different_constraints,
            ),
        ] {
            if !properties.is_empty() {
                writeln!(f, " {title}")?;
                for (property, descriptions) in properties {
                    writeln!(f, "  - {property}: {descriptions}")?;
                }
            }
        }
        if !self.properties1.is_empty() {
            writeln!(f, " Properties in shape 1 that are not in shape 2:")?;
            for (property, descr) in self.properties1.iter() {
                writeln!(f, "  - {property}: {descr}")?;
            }
        }
        if !self.properties2.is_empty() {
            writeln!(f, " Properties in shape 2 that are not in shape 1:")?;
            for (property, descr) in self.properties2.iter() {
                writeln!(f, "  - {property}: {descr}")?;
            }
        }
        for (title, expressions) in [
            ("Equal triple expressions:", &self.equal_expressions),
            (
                "Triple expressions in shape 1 that are not in shape 2:",
                &self.expressions1,
            ),
            (
                "Triple expressions in shape 2 that are not in shape 1:",
                &self.expressions2,
            ),
        ] {
            if !expressions.is_empty() {
                writeln!(f, " {title}")?;
                for expression in expressions {
                    writeln!(f, "  - {expression}")?;
                }
            }
        }
        Ok(())
    }
}

impl Display for EqualProperty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "\n  - descr1: {}",
            self.description1.as_ref().map(ToString::to_string).unwrap_or_default()
        )?;
        writeln!(
            f,
            "  - descr2: {}",
            self.description2.as_ref().map(ToString::to_string).unwrap_or_default()
        )?;
        Ok(())
    }
}

impl Display for DiffProperty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "\n  - descr: {}",
            self.description.as_ref().map(ToString::to_string).unwrap_or_default()
        )?;
        Ok(())
    }
}

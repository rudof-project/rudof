use crate::ComparatorError;
use coshamo::{Path, Shape, TripleExpr, ValueConstraint};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Display,
};

// Shapes Comparison: Captures the results of comparing two shapes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaCo {
    equal_properties: HashMap<Path, EqualProperty>,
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
            properties1: HashMap::new(),
            properties2: HashMap::new(),
            equal_expressions: BTreeSet::new(),
            expressions1: BTreeSet::new(),
            expressions2: BTreeSet::new(),
        }
    }

    /// Compares the properties of two shapes. It pairs them by path only: a property of both
    /// shapes is in `equal_properties` even if its constraints are different. The triple expressions
    /// are only equal if all their parts are.
    pub fn compare(shape1: &Shape, shape2: &Shape) -> Self {
        let mut shaco = ShaCo::new();
        for (path, property1) in shape1.properties() {
            let description1 = ValueDescription::new(path, property1.value());
            match shape2.properties().get(path) {
                Some(property2) => {
                    let description2 = ValueDescription::new(path, property2.value());
                    shaco.add_equals_property(path.clone(), description1, description2);
                },
                None => shaco.add_diff_property1(path.clone(), description1),
            }
        }
        for (path, property2) in shape2.properties() {
            if !shape1.properties().contains_key(path) {
                shaco.add_diff_property2(path.clone(), ValueDescription::new(path, property2.value()));
            }
        }
        let (expressions1, expressions2) = (shape1.expressions(), shape2.expressions());
        shaco.equal_expressions = expressions1 & expressions2;
        shaco.expressions1 = expressions1 - expressions2;
        shaco.expressions2 = expressions2 - expressions1;
        shaco
    }

    pub fn add_equals_property(&mut self, path: Path, descr1: ValueDescription, descr2: ValueDescription) {
        self.equal_properties.insert(
            path,
            EqualProperty {
                description1: Some(descr1),
                description2: Some(descr2),
            },
        );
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
}

fn is_any(value: &ValueConstraint) -> bool {
    *value == ValueConstraint::Any
}

impl ValueDescription {
    pub fn new(path: &Path, value: &ValueConstraint) -> Self {
        ValueDescription {
            iri_ref: path.clone(),
            value_constraint: value.clone(),
        }
    }
}

impl Display for ValueDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "  - value: {}", self.iri_ref)?;
        writeln!(f, "  - datatype: {}", self.value_constraint)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqualProperty {
    #[serde(skip_serializing_if = "Option::is_none")]
    description1: Option<ValueDescription>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description2: Option<ValueDescription>,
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

use super::{SelectQuery, ShEx2SparqlConfig, ShEx2SparqlError, TriplePattern, Var, VarBuilder};
use coshamo::{CoShaMo, Path, Shape, ShapeLabel, ValueConstraint};
use std::collections::HashSet;

/// Converts a shape of a CoShaMo model to a SPARQL query that finds the values of its properties.
pub struct CoShaMo2Sparql {
    config: ShEx2SparqlConfig,
}

impl CoShaMo2Sparql {
    pub fn new(config: &ShEx2SparqlConfig) -> Self {
        CoShaMo2Sparql { config: config.clone() }
    }

    /// Converts the shape with a label, or the first shape of the model.
    pub fn convert(&self, coshamo: &CoShaMo, shape: Option<&ShapeLabel>) -> Result<SelectQuery, ShEx2SparqlError> {
        let label = match shape {
            Some(label) => label,
            None => coshamo.shapes().keys().next().ok_or(ShEx2SparqlError::NoShapes)?,
        };
        let mut builder = QueryBuilder {
            this: Var::new(self.config.this_variable_name()),
            coshamo,
            visited: HashSet::new(),
            variables: VarBuilder::new(),
            patterns: Vec::new(),
        };
        builder.add_shape(label)?;
        Ok(SelectQuery::new()
            .with_prefixmap(Some(coshamo.prefixmap().clone()))
            .with_patterns(builder.patterns))
    }
}

struct QueryBuilder<'a> {
    this: Var,
    coshamo: &'a CoShaMo,
    visited: HashSet<&'a ShapeLabel>,
    variables: VarBuilder,
    patterns: Vec<TriplePattern>,
}

impl<'a> QueryBuilder<'a> {
    fn add_shape(&mut self, label: &'a ShapeLabel) -> Result<(), ShEx2SparqlError> {
        if !self.visited.insert(label) {
            return Ok(());
        }
        let shape = self.coshamo.shape(label);
        let shape = shape.ok_or_else(|| ShEx2SparqlError::ShapeNotFound { label: label.clone() })?;
        for label in shape.extends() {
            self.add_shape(label)?;
        }
        self.add_properties(shape);
        for constraint in shape.constraint().conjuncts() {
            match constraint {
                ValueConstraint::Ref(label) => self.add_shape(label)?,
                ValueConstraint::Shape(shape) => self.add_properties(shape),
                other => return Err(ShEx2SparqlError::not_implemented(&format!("{other} in a shape"))),
            }
        }
        Ok(())
    }

    // TODO: use the cardinalities and the constraints on the values
    fn add_properties(&mut self, shape: &Shape) {
        for (path, _) in shape.property_ranges() {
            let value = self.variable(&path);
            self.patterns.push(if path.is_inverse() {
                TriplePattern::new(&value, &path.inverse(), &self.this)
            } else {
                TriplePattern::new(&self.this, &path, &value)
            });
        }
    }

    /// The local name of the predicate, if there is only one and it can be the name of a variable.
    fn variable(&mut self, path: &Path) -> Var {
        let is_name = |name: &String| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        let prefixmap = self.coshamo.prefixmap();
        let name = path
            .predicate()
            .and_then(|predicate| prefixmap.qualify_local(predicate));
        match name.filter(is_name) {
            Some(name) => Var::new(&name),
            None => self.variables.generate(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spargebra::SparqlParser;

    #[test]
    fn property_paths_are_paths_in_the_query() {
        let source = r#"
prefixes: { ex: http://example.org/ }
shapes:
  ex:S:
    properties:
      "ex:p/ex:q": { uniqueLang: true }
      "(ex:p|^ex:q)*": { card: 0..* }
"#;
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        let converter = CoShaMo2Sparql::new(&ShEx2SparqlConfig::default());
        let query = converter.convert(&coshamo, None).unwrap().to_string();
        SparqlParser::new().parse_query(&query).unwrap();
        for pattern in ["?this ex:p/ex:q ?var1 .", "?this (ex:p|^ex:q)* ?var2 ."] {
            assert!(query.contains(pattern), "{pattern}: {query}");
        }
    }
}

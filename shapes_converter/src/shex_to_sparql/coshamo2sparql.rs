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

    /// Converts the shape with a label, or else the start shape, or else the first shape.
    pub fn convert(&self, coshamo: &CoShaMo, shape: Option<&ShapeLabel>) -> Result<SelectQuery, ShEx2SparqlError> {
        let mut builder = QueryBuilder {
            this: Var::new(self.config.this_variable_name()),
            coshamo,
            visited: HashSet::new(),
            variables: VarBuilder::new(),
            patterns: Vec::new(),
        };
        match (shape, coshamo.start()) {
            (Some(label), _) => builder.add_shape(label)?,
            (None, Some(start)) => builder.add_constraint(start)?,
            (None, None) => {
                let first = coshamo.shapes().keys().next();
                builder.add_shape(first.ok_or(ShEx2SparqlError::NoShapes)?)?;
            },
        }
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
        self.add_properties(shape)?;
        self.add_constraint(shape.constraint())
    }

    fn add_constraint(&mut self, constraint: &'a ValueConstraint) -> Result<(), ShEx2SparqlError> {
        for constraint in constraint.conjuncts() {
            match constraint {
                ValueConstraint::Ref(label) => self.add_shape(label)?,
                ValueConstraint::Shape(shape) => self.add_properties(shape)?,
                other => return Err(ShEx2SparqlError::not_implemented(&format!("{other} in a shape"))),
            }
        }
        Ok(())
    }

    // TODO: use the cardinalities and the constraints on the values
    fn add_properties(&mut self, shape: &Shape) -> Result<(), ShEx2SparqlError> {
        for (path, _) in shape.property_ranges() {
            if let Path::NonAsserted(_) = path {
                let msg = format!("the non-asserted triples of {path}");
                return Err(ShEx2SparqlError::not_implemented(&msg));
            }
            let value = self.variable(&path);
            self.patterns.push(if path.is_inverse() {
                TriplePattern::new(&value, &path.inverse(), &self.this)
            } else {
                TriplePattern::new(&self.this, &path, &value)
            });
        }
        Ok(())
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
    use crate::test_utils::parse;
    use coshamo::{ConversionOptions, ShEx2CoShaMo};
    use rudof_iri::IriS;
    use spargebra::SparqlParser;

    fn query(shex_str: &str, shape: Option<&str>) -> Result<String, String> {
        let schema = parse(&format!("prefix : <http://example.org/>\n{shex_str}"));
        let options = ConversionOptions::new().with_outline(true);
        let converter = ShEx2CoShaMo::new(options);
        let coshamo = converter.convert(&schema).map_err(|e| e.to_string())?;
        let iri = |local| ShapeLabel::Iri(IriS::new_unchecked(&format!("http://example.org/{local}")));
        let shape = shape.map(iri);
        let query = CoShaMo2Sparql::new(&ShEx2SparqlConfig::default()).convert(&coshamo, shape.as_ref());
        let query = query.map_err(|e| e.to_string())?.to_string();
        SparqlParser::new().parse_query(&query).map_err(|e| e.to_string())?;
        let patterns = query.lines().filter(|line| line.contains('?')).map(str::trim);
        Ok(patterns.collect::<Vec<_>>().join(" "))
    }

    #[test]
    fn the_query_has_the_patterns_of_the_selected_shape() {
        let schema = ":S { :p . } :T EXTENDS @:S { ^:q . ; <http://other.org/r> . }";
        assert_eq!(query(schema, None).unwrap(), "?this :p ?p .");
        assert_eq!(
            query(schema, Some("T")).unwrap(),
            "?this :p ?p . ?q :q ?this . ?this <http://other.org/r> ?var1 ."
        );
        assert!(
            query(schema, Some("U"))
                .unwrap_err()
                .to_string()
                .contains("http://example.org/U")
        );
        let start = format!("start = @:T\n{schema}");
        assert_eq!(query(&start, None).unwrap(), query(schema, Some("T")).unwrap());
        assert_eq!(
            query(&format!("start = {{ :s . }}\n{schema}"), None).unwrap(),
            "?this :s ?s ."
        );
    }

    #[test]
    fn a_query_cannot_have_non_asserted_triples() {
        let error = query(":S { NONASSERTED :p . }", None).unwrap_err();
        assert!(error.contains("the non-asserted triples"), "{error}");
        assert_eq!(query(":S { :p . {| :q . |} }", None).unwrap(), "?this :p ?p .");
    }

    #[test]
    fn a_recursive_shape_ends() {
        let error = query(":S @:T AND { :p . } :T @:S OR { :q . }", None).unwrap_err();
        assert!(error.contains("in a shape"), "{error}");
        assert_eq!(
            query(":S @:T AND { :p . } :T { :q @:S }", None).unwrap(),
            "?this :p ?p . ?this :q ?q ."
        );
    }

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

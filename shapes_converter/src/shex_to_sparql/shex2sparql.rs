use super::coshamo2sparql::CoShaMo2Sparql;
use super::{SelectQuery, ShEx2SparqlConfig, ShEx2SparqlError};
use coshamo::{ConversionOptions, ShEx2CoShaMo, ShapeLabel};
use prefixmap::IriRef;
use shex_ast::{Schema, ShapeExpr, ShapeExprLabel};

/// Converts ShEx schemas to SPARQL queries through [`CoShaMo`](coshamo::CoShaMo).
pub struct ShEx2Sparql {
    converter: CoShaMo2Sparql,
}

impl ShEx2Sparql {
    pub fn new(config: &ShEx2SparqlConfig) -> ShEx2Sparql {
        ShEx2Sparql {
            converter: CoShaMo2Sparql::new(config),
        }
    }

    /// Converts a shape. By default, it is the start shape, or the first one if there is no start
    /// shape.
    pub fn convert(&self, shex: &Schema, maybe_shape: Option<IriRef>) -> Result<SelectQuery, ShEx2SparqlError> {
        let converter = ShEx2CoShaMo::new(ConversionOptions::new().with_outline(true));
        let prefixmap = shex.prefixmap().unwrap_or_default();
        let mut coshamo = converter.convert(shex)?;
        let label = match (maybe_shape, shex.start()) {
            (Some(shape), _) => Some(ShapeLabel::Iri(prefixmap.resolve_iriref(shape)?)),
            (None, Some(ShapeExpr::Ref(ShapeExprLabel::IriRef { value }))) => {
                Some(ShapeLabel::Iri(prefixmap.resolve_iriref(value)?))
            },
            (None, Some(start)) => {
                // The model has no start shape
                let label = ShapeLabel::BNode("start".to_owned());
                coshamo.add_shape(label.clone(), converter.convert_shape(&start, &prefixmap)?)?;
                Some(label)
            },
            (None, None) => None,
        };
        let query = self.converter.convert(&coshamo, label.as_ref())?;
        Ok(query.with_base(shex.base()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rudof_iri::iri;
    use spargebra::SparqlParser;

    #[test]
    fn test_simple() {
        let shex_str = "\
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
  :name xsd:string ;
  :knows @<Person>
}";
        let schema = shex_ast::compact::ShExParser::parse(shex_str, None, &iri!("http://default/")).unwrap();
        let query_str = "\
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

Select * where {
    ?this :name  ?name  .
    ?this :knows ?knows
}";
        let expected_query = SparqlParser::new().parse_query(query_str).unwrap();
        let converted_query = ShEx2Sparql::new(&ShEx2SparqlConfig::default())
            .convert(&schema, None)
            .unwrap();
        let converted_query_str = format!("{converted_query}");
        let converted_query_parsed = SparqlParser::new().parse_query(converted_query_str.as_str()).unwrap();

        assert_eq!(converted_query_parsed, expected_query);
    }

    fn query(shex_str: &str, shape: Option<&str>) -> Result<String, String> {
        let shex_str = format!("prefix : <http://example.org/>\n{shex_str}");
        let schema = shex_ast::compact::ShExParser::parse(&shex_str, None, &iri!("http://default/"));
        let schema = schema.map_err(|e| e.to_string())?;
        let shape = shape.map(|local| prefixmap::IriRef::prefixed("", local));
        let query = ShEx2Sparql::new(&ShEx2SparqlConfig::default()).convert(&schema, shape);
        let query = query.map_err(|e| e.to_string())?;
        let query = query.to_string();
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
    fn a_recursive_shape_ends() {
        let error = query(":S @:T AND { :p . } :T @:S OR { :q . }", None).unwrap_err();
        assert!(error.contains("in a shape"), "{error}");
        assert_eq!(
            query(":S @:T AND { :p . } :T { :q @:S }", None).unwrap(),
            "?this :p ?p . ?this :q ?q ."
        );
    }
}

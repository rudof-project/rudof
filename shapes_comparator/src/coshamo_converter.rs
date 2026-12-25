use crate::{ComparatorConfig, ComparatorError};
use coshamo::{ConversionOptions, ShEx2CoShaMo, Shacl2CoShaMo, Shape};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use shacl::ir::{IRSchema, IRShape};
use shex_ast::Schema;
use sparql_service::ServiceDescription;
use std::str::FromStr;

/// Selects a shape of a schema and converts it to CoShaMo.
///
/// The conversion is lossy: a comparison skips features such as `CLOSED` or annotations.
#[derive(Clone, Debug)]
pub struct CoShaMoConverter {
    options: ConversionOptions,
}

impl CoShaMoConverter {
    pub fn new(config: &ComparatorConfig) -> Self {
        CoShaMoConverter {
            options: ConversionOptions::new()
                .with_lossy(true)
                .with_ignore_value_constraints(config.ignore_value_constraints()),
        }
    }

    pub fn populate_from_service(
        &self,
        _service: ServiceDescription,
        _label: &Option<String>,
    ) -> Result<Shape, ComparatorError> {
        Ok(Shape::new())
    }

    pub fn populate_from_shex(&self, schema: &Schema, label: Option<&str>) -> Result<Shape, ComparatorError> {
        let label = require_label(label)?;
        let not_found = |error: String| {
            let available = schema.shapes().unwrap_or_default();
            shape_not_found(label, available.iter().map(|s| s.id().to_string()), error)
        };
        let shape = schema
            .find_shape(label)
            .map_err(|e| not_found(e.to_string()))?
            .ok_or_else(|| not_found("Shape not found".to_owned()))?;
        let prefixmap = schema.prefixmap().unwrap_or_default();
        Ok(ShEx2CoShaMo::new(self.options).convert_shape(&shape, &prefixmap)?)
    }

    pub fn populate_from_shacl(&self, schema: &IRSchema, label: Option<&str>) -> Result<Shape, ComparatorError> {
        let label = require_label(label)?;
        let not_found = |error: String| {
            let mut available: Vec<String> = schema
                .iter()
                .filter(|(_, shape)| matches!(shape, IRShape::NodeShape(_)))
                .map(|(id, _)| id.to_string())
                .collect();
            available.sort();
            shape_not_found(label, available.into_iter(), error)
        };
        let iri = IriS::from_str(label).map_err(|e| not_found(e.to_string()))?;
        match schema.get_shape(&Object::Iri(iri)) {
            Some(IRShape::NodeShape(shape)) => Ok(Shacl2CoShaMo::new(self.options).convert_shape(shape, schema)?),
            Some(IRShape::PropertyShape(_)) => Err(not_found("It is a property shape".to_owned())),
            None => Err(not_found("Shape not found".to_owned())),
        }
    }
}

fn require_label(label: Option<&str>) -> Result<&str, ComparatorError> {
    label.ok_or(ComparatorError::NoShapeLabelProvided)
}

fn shape_not_found(label: &str, available: impl Iterator<Item = String>, error: String) -> ComparatorError {
    let available: Vec<String> = available.collect();
    ComparatorError::ShapeNotFound {
        label: label.to_owned(),
        available_shapes: if available.is_empty() {
            "No Shapes".to_owned()
        } else {
            available.join(", ")
        },
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShaCo;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;
    use shex_ast::ShExParser;

    const S: Option<&str> = Some("http://example.org/S");

    fn converter() -> CoShaMoConverter {
        CoShaMoConverter::new(&ComparatorConfig::default())
    }

    fn shex(source: &str) -> Schema {
        let source = format!("PREFIX : <http://example.org/>\n{source}");
        ShExParser::parse(&source, None, &IriS::new_unchecked("http://example.org/schema")).unwrap()
    }

    fn shacl(source: &str) -> IRSchema {
        let source = format!("PREFIX : <http://example.org/>\nPREFIX sh: <http://www.w3.org/ns/shacl#>\n{source}");
        IRSchema::from_str(&source, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
    }

    #[test]
    fn other_shapes_and_skippable_features_do_not_prevent_the_conversion() {
        let schema = shex(":S CLOSED { :p IRI // :note 1 }\n:T { :p . | :q . }");
        let shape1 = converter().populate_from_shex(&schema, S).unwrap();
        let schema = shacl(
            ":S a sh:NodeShape ; sh:targetNode :s ; sh:property [ sh:path :p ; sh:nodeKind sh:IRI ; sh:name \"p\" ] .\n\
             :T a sh:NodeShape ; sh:or ( :S :S ) .",
        );
        let shape2 = converter().populate_from_shacl(&schema, S).unwrap();
        let shaco = serde_json::to_value(ShaCo::compare(&shape1, &shape2)).unwrap();
        assert_eq!(shaco["equal_properties"].as_object().unwrap().len(), 1);
        assert_eq!(shaco["properties1"], serde_json::json!({}));
        assert_eq!(shaco["properties2"], serde_json::json!({}));
    }

    #[test]
    fn errors_name_the_available_shapes() {
        let shacl = shacl(":T a sh:NodeShape ; sh:property :P . :P sh:path :p .");
        let error = converter().populate_from_shacl(&shacl, S).unwrap_err().to_string();
        assert!(error.contains("Available shapes: http://example.org/T:"), "{error}");
        let error = converter()
            .populate_from_shex(&shex(":T { }"), S)
            .unwrap_err()
            .to_string();
        assert!(error.contains("Available shapes: http://example.org/T:"), "{error}");
        assert!(matches!(
            converter().populate_from_shacl(&shacl, None),
            Err(ComparatorError::NoShapeLabelProvided)
        ));
    }
}

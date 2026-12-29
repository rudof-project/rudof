use crate::{ComparatorConfig, ComparatorError};
use coshamo::{ConversionOptions, ShEx2CoShaMo, Shacl2CoShaMo, Shape, ValueConstraint};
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
        check_properties(
            label,
            ShEx2CoShaMo::new(self.options).convert_shape(&shape, &prefixmap)?,
        )
    }

    pub fn populate_from_shacl(&self, schema: &IRSchema, label: Option<&str>) -> Result<Shape, ComparatorError> {
        let label = require_label(label)?;
        let not_found = |error: String| {
            let mut available: Vec<String> = schema
                .iter()
                .filter(|(id, shape)| matches!(shape, IRShape::NodeShape(_)) || matches!(id, Object::Iri(_)))
                .map(|(id, _)| id.to_string())
                .collect();
            available.sort();
            shape_not_found(label, available.into_iter(), error)
        };
        let iri = IriS::from_str(label).map_err(|e| not_found(e.to_string()))?;
        match schema.get_shape(&Object::Iri(iri)) {
            Some(shape) => check_properties(label, Shacl2CoShaMo::new(self.options).convert_shape(shape, schema)?),
            None => Err(not_found("Shape not found".to_owned())),
        }
    }
}

/// The comparison only sees [`Shape::properties`] and [`Shape::expressions`].
fn check_properties(label: &str, shape: Shape) -> Result<Shape, ComparatorError> {
    if has_shapes(shape.constraint()) {
        return Err(ComparatorError::HiddenProperties {
            label: label.to_owned(),
            constraint: shape.constraint().to_string(),
        });
    }
    Ok(shape)
}

fn has_shapes(constraint: &ValueConstraint) -> bool {
    match constraint {
        ValueConstraint::Ref(_) | ValueConstraint::Shape(_) => true,
        ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => constraints.iter().any(has_shapes),
        ValueConstraint::Not(constraint) => has_shapes(constraint),
        ValueConstraint::TripleTerm(triple_term) => triple_term.parts().into_iter().any(has_shapes),
        ValueConstraint::Any
        | ValueConstraint::Datatype(_)
        | ValueConstraint::NodeKind(_)
        | ValueConstraint::Class(_)
        | ValueConstraint::Values(_)
        | ValueConstraint::Stem(_)
        | ValueConstraint::Language(_)
        | ValueConstraint::Direction(_)
        | ValueConstraint::Facet(_) => false,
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
    fn a_predicate_and_its_inverse_are_different() {
        let shape1 = converter()
            .populate_from_shex(&shex(":S { ^:p IRI * ; :p . }"), S)
            .unwrap();
        let schema = shacl(":S a sh:NodeShape ; sh:property [ sh:path [ sh:inversePath :p ] ; sh:nodeKind sh:IRI ] .");
        let shape2 = converter().populate_from_shacl(&schema, S).unwrap();
        let shaco = serde_json::to_value(ShaCo::compare(&shape1, &shape2)).unwrap();
        assert!(
            shaco["equal_properties"]["^http://example.org/p"].is_object(),
            "{shaco}"
        );
        assert!(shaco["properties1"]["http://example.org/p"].is_object(), "{shaco}");
    }

    #[test]
    fn property_paths_and_set_constraints_are_compared() {
        let shape = |property: &str| {
            let path = "sh:path ( :p [ sh:zeroOrMorePath :q ] )";
            let schema = shacl(&format!(
                ":S a sh:NodeShape ; sh:property [ {path} ] , [ sh:path :r {property} ] ."
            ));
            converter().populate_from_shacl(&schema, S).unwrap()
        };
        let comparison = ShaCo::compare(&shape("; sh:lessThan :s"), &shape(""));
        let shaco = serde_json::to_value(&comparison).unwrap();
        let path = "<http://example.org/p>/<http://example.org/q>*";
        assert!(shaco["equal_properties"][path].is_object(), "{shaco}");
        let different = &shaco["different_constraints"]["http://example.org/r"];
        assert_eq!(
            different["description1"]["set_constraints"],
            serde_json::json!([{ "LessThan": "http://example.org/s" }])
        );
        assert!(different["description2"].get("set_constraints").is_none(), "{shaco}");
        assert!(
            comparison.to_string().contains("- lessThan(http://example.org/s)"),
            "{comparison}"
        );
        let same = ShaCo::compare(&shape("; sh:lessThan :s"), &shape("; sh:lessThan :s"));
        let same = serde_json::to_value(&same).unwrap();
        assert!(same["equal_properties"]["http://example.org/r"].is_object(), "{same}");
    }

    #[test]
    fn properties_with_different_cardinalities_are_not_equal() {
        let shape1 = converter()
            .populate_from_shex(&shex(":S { :one . ; :any . * ; :some . {2,5} ; :p IRI }"), S)
            .unwrap();
        // Without sh:minCount and sh:maxCount, a property can have any number of values
        let schema = shacl(
            ":S a sh:NodeShape ;
               sh:property [ sh:path :one ; sh:minCount 1 ; sh:maxCount 1 ] , [ sh:path :any ] ,
                 [ sh:path :some ; sh:minCount 2 ] , [ sh:path :p ; sh:nodeKind sh:IRI ] .",
        );
        let shape2 = converter().populate_from_shacl(&schema, S).unwrap();
        let comparison = ShaCo::compare(&shape1, &shape2);
        let shaco = serde_json::to_value(&comparison).unwrap();
        let names = |key: &str| {
            let mut names: Vec<String> = shaco[key].as_object().unwrap().keys().cloned().collect();
            names.sort();
            names
        };
        assert_eq!(
            names("equal_properties"),
            ["http://example.org/any", "http://example.org/one"]
        );
        assert_eq!(
            names("different_cardinalities"),
            ["http://example.org/p", "http://example.org/some"]
        );
        assert!(names("properties1").is_empty() && names("properties2").is_empty());

        let some = &shaco["different_cardinalities"]["http://example.org/some"];
        assert_eq!(
            some["description1"]["cardinality"],
            serde_json::json!({ "min": 2, "max": 5 })
        );
        assert_eq!(
            some["description2"]["cardinality"],
            serde_json::json!({ "min": 2, "max": null })
        );
        let text = comparison.to_string();
        for line in [
            "Properties with different cardinalities:",
            "- cardinality: 2..5",
            "- cardinality: 2..*",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
    }

    #[test]
    fn properties_with_different_value_constraints_are_not_equal() {
        let schema1 = shex(":S { :same IRI OR LITERAL ; :kind IRI ; :both [ 1 2 ] ; :any . }");
        // The order of the operands has no meaning
        let schema2 = shex(":S { :same LITERAL OR IRI ; :kind LITERAL ; :both [ 1 ] * ; :any IRI }");
        let compare = |config: &ComparatorConfig| {
            let converter = CoShaMoConverter::new(config);
            let shape1 = converter.populate_from_shex(&schema1, S).unwrap();
            let shape2 = converter.populate_from_shex(&schema2, S).unwrap();
            ShaCo::compare(&shape1, &shape2)
        };
        let names = |shaco: &ShaCo, key: &str| {
            let shaco = serde_json::to_value(shaco).unwrap();
            let mut names: Vec<String> = shaco[key]
                .as_object()
                .map(|properties| {
                    properties
                        .keys()
                        .map(|p| p.replace("http://example.org/", ":"))
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            names
        };

        let shaco = compare(&ComparatorConfig::default());
        assert_eq!(names(&shaco, "equal_properties"), [":same"]);
        assert_eq!(names(&shaco, "different_constraints"), [":any", ":both", ":kind"]);
        // Both the cardinality and the value constraint are different
        assert_eq!(names(&shaco, "different_cardinalities"), [":both"]);
        let text = shaco.to_string();
        assert!(text.contains("Properties with different value constraints:"), "{text}");

        let shaco = compare(&ComparatorConfig::default().with_ignore_value_constraints(true));
        assert_eq!(names(&shaco, "equal_properties"), [":any", ":kind", ":same"]);
        assert!(names(&shaco, "different_constraints").is_empty());
        assert_eq!(names(&shaco, "different_cardinalities"), [":both"]);
    }

    #[test]
    fn different_reifiers_are_different_constraints() {
        let shape = |source: &str| converter().populate_from_shex(&shex(source), S).unwrap();
        let with_reifiers = shape(":S { :p IRI {| :source IRI |} ; :q . }");
        let shaco = ShaCo::compare(&with_reifiers, &shape(":S { :p IRI ; :q . }"));
        let shaco = serde_json::to_value(shaco).unwrap();
        let has = |shaco: &serde_json::Value, key: &str, name: &str| {
            shaco[key][format!("http://example.org/{name}")].is_object()
        };
        assert!(
            has(&shaco, "different_constraints", "p") && !has(&shaco, "equal_properties", "p"),
            "{shaco}"
        );
        assert!(has(&shaco, "equal_properties", "q"), "{shaco}");
        let shaco = ShaCo::compare(&with_reifiers, &with_reifiers);
        let shaco = serde_json::to_value(shaco).unwrap();
        assert!(has(&shaco, "equal_properties", "p"), "{shaco}");
    }

    #[test]
    fn repeated_properties_are_not_a_conjunction() {
        let shape1 = converter()
            .populate_from_shex(&shex(":S { :p IRI ; :p LITERAL ; :q . }"), S)
            .unwrap();
        let compare = |properties: &str| {
            let schema = shacl(&format!(
                ":S a sh:NodeShape ; sh:property [ sh:path :q ] , {properties} ."
            ));
            let shape2 = converter().populate_from_shacl(&schema, S).unwrap();
            let shaco = serde_json::to_value(ShaCo::compare(&shape1, &shape2)).unwrap();
            let count = |key: &str| shaco[key].as_array().map_or(0, Vec::len);
            (
                count("equal_expressions"),
                count("expressions1"),
                shaco["properties2"].as_object().unwrap().len(),
            )
        };
        let repeated = "[ sh:path :p ; sh:minCount 2 ; sh:maxCount 2 ] ,
            [ sh:path :p ; sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1 ] ,
            [ sh:path :p ; sh:qualifiedValueShape [ sh:nodeKind sh:Literal ] ; sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1 ]";
        assert_eq!(compare(repeated), (1, 0, 0));
        let conjunctive = "[ sh:path :p ; sh:nodeKind sh:IRI ] , [ sh:path :p ; sh:nodeKind sh:Literal ]";
        assert_eq!(compare(conjunctive), (0, 1, 1));
    }

    #[test]
    fn other_shapes_and_skippable_features_do_not_prevent_the_conversion() {
        let schema = shex(":S CLOSED { :p IRI * // :note 1 }\n:T { :p . | :q . }");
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
    fn properties_in_logical_operators_are_errors() {
        for source in [
            ":S { :p . } OR { :q . }",
            ":S NOT { :p . }",
            ":S { :p . } AND @:T :T { :q . }",
            ":S { :p . } AND NOT @:T :T { :q . }",
            ":S CLOSED { :p . } AND { :q . }",
        ] {
            let error = converter()
                .populate_from_shex(&shex(source), S)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("http://example.org/S: it has properties in"),
                "{source}: {error}"
            );
        }
        let schema = shacl(":S sh:or ( [ sh:path :p ] [ sh:nodeKind sh:IRI ] ) .");
        assert!(converter().populate_from_shacl(&schema, S).is_err());

        for source in [
            ":S IRI AND { :p . }",
            ":S { :p . } AND { :q . }",
            ":S { :p . } AND (IRI OR NOT xsd:string)",
            ":S { :p @:S OR { :q . } }",
        ] {
            let source = format!("PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n{source}");
            let shape = converter().populate_from_shex(&shex(&source), S).unwrap();
            assert!(!shape.properties().is_empty(), "{source}");
        }
    }

    #[test]
    fn a_property_shape_is_a_shape_with_one_property() {
        let schema = shacl(":T a sh:NodeShape ; sh:property :S . :S sh:path :p ; sh:minCount 1 ; sh:maxCount 1 .");
        let shape = converter().populate_from_shacl(&schema, S).unwrap();
        let expected = converter().populate_from_shex(&shex(":S { :p . }"), S).unwrap();
        assert_eq!(shape, expected);
    }

    #[test]
    fn errors_name_the_available_shapes() {
        let shacl = shacl(":T a sh:NodeShape ; sh:property :P . :P sh:path :p .");
        let error = converter().populate_from_shacl(&shacl, S).unwrap_err().to_string();
        assert!(
            error.contains("Available shapes: http://example.org/P, http://example.org/T:"),
            "{error}"
        );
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

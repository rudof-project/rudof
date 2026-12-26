use crate::{
    Rudof, RudofConfig,
    api::comparison::implementations::show_schema_comparison::show_schema_comparison,
    formats::{ComparisonFormat, ComparisonMode, InputSpec, ResultComparisonFormat},
};

/// Helper: serialize comparison to string with shape labels
fn serialize_comparison_to_string(
    rudof: &mut Rudof,
    schema1: &InputSpec,
    schema2: &InputSpec,
    mode1: &ComparisonMode,
    mode2: &ComparisonMode,
    format1: &ComparisonFormat,
    format2: &ComparisonFormat,
    shape1: Option<&str>,
    shape2: Option<&str>,
    result_format: &ResultComparisonFormat,
) -> String {
    let mut buffer = Vec::new();

    show_schema_comparison(
        rudof,
        schema1,
        schema2,
        None,
        None,
        None,
        format1,
        format2,
        mode1,
        mode2,
        shape1,
        shape2,
        None,
        Some(result_format),
        &mut buffer,
    )
    .unwrap();

    String::from_utf8(buffer).unwrap()
}

#[test]
fn test_compare_identical_shex_schemas() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:age xsd:integer ?
}
        "#,
    );

    let serialized = serialize_comparison_to_string(
        &mut rudof,
        &schema,
        &schema,
        &ComparisonMode::ShEx,
        &ComparisonMode::ShEx,
        &ComparisonFormat::ShExC,
        &ComparisonFormat::ShExC,
        Some("http://example.org/Person"),
        Some("http://example.org/Person"),
        &ResultComparisonFormat::Internal,
    );

    // Identical schemas should show some form of equality or empty differences
    assert!(!serialized.is_empty());

    println!(
        "\n===== test_compare_identical_shex_schemas =====\n{serialized}\n============================================"
    );
}

#[test]
fn test_compare_different_shex_schemas() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema1 = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:age xsd:integer ?
}
        "#,
    );

    let schema2 = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:email xsd:string
}
        "#,
    );

    let serialized = serialize_comparison_to_string(
        &mut rudof,
        &schema1,
        &schema2,
        &ComparisonMode::ShEx,
        &ComparisonMode::ShEx,
        &ComparisonFormat::ShExC,
        &ComparisonFormat::ShExC,
        Some("http://example.org/Person"),
        Some("http://example.org/Person"),
        &ResultComparisonFormat::Internal,
    );

    // Different schemas should show differences
    assert!(!serialized.is_empty());

    println!(
        "\n===== test_compare_different_shex_schemas =====\n{serialized}\n============================================"
    );
}

#[test]
fn test_compare_shex_schemas_json_output() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema1 = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string
}
        "#,
    );

    let schema2 = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:age xsd:integer
}
        "#,
    );

    let serialized = serialize_comparison_to_string(
        &mut rudof,
        &schema1,
        &schema2,
        &ComparisonMode::ShEx,
        &ComparisonMode::ShEx,
        &ComparisonFormat::ShExC,
        &ComparisonFormat::ShExC,
        Some("http://example.org/Person"),
        Some("http://example.org/Person"),
        &ResultComparisonFormat::Json,
    );

    // JSON output should be valid JSON
    assert!(serialized.contains('{') && serialized.contains('}'));

    println!(
        "\n===== test_compare_shex_schemas_json_output =====\n{serialized}\n============================================"
    );
}

#[test]
fn test_compare_complex_shex_schemas() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema1 = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:email xsd:string * ;
    schema:knows @:Person *
}

:Organization {
    schema:name xsd:string ;
    schema:employee @:Person +
}
        "#,
    );

    let schema2 = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:email xsd:string + ;
    schema:worksWith @:Person *
}

:Organization {
    schema:legalName xsd:string ;
    schema:member @:Person +
}
        "#,
    );

    let serialized = serialize_comparison_to_string(
        &mut rudof,
        &schema1,
        &schema2,
        &ComparisonMode::ShEx,
        &ComparisonMode::ShEx,
        &ComparisonFormat::ShExC,
        &ComparisonFormat::ShExC,
        Some("http://example.org/Person"),
        Some("http://example.org/Person"),
        &ResultComparisonFormat::Json,
    );

    // Complex comparison with multiple shapes and properties
    assert!(serialized.contains('{') && serialized.contains('}'));

    println!(
        "\n===== test_compare_complex_shex_schemas =====\n{serialized}\n============================================"
    );
}

const PERSON_SHEX: &str = r#"
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person { :name xsd:string }
"#;

fn compare_with_shex(mode2: ComparisonMode, format2: ComparisonFormat, schema2: &str) -> serde_json::Value {
    let mut rudof = Rudof::new(RudofConfig::default());
    let label = Some("http://example.org/Person");
    let json = serialize_comparison_to_string(
        &mut rudof,
        &InputSpec::str(PERSON_SHEX),
        &InputSpec::str(schema2),
        &ComparisonMode::ShEx,
        &mode2,
        &ComparisonFormat::ShExC,
        &format2,
        label,
        label,
        &ResultComparisonFormat::Json,
    );
    serde_json::from_str(&json).unwrap()
}

#[test]
fn test_compare_shapes_with_one_property() {
    let result = compare_with_shex(ComparisonMode::ShEx, ComparisonFormat::ShExC, PERSON_SHEX);
    let description = serde_json::json!({
        "iri_ref": "http://example.org/name",
        "value_constraint": { "Datatype": "http://www.w3.org/2001/XMLSchema#string" },
        "cardinality": { "min": 1, "max": 1 }
    });
    assert_eq!(
        result,
        serde_json::json!({
            "equal_properties": {
                "http://example.org/name": { "description1": description, "description2": description }
            },
            "properties1": {},
            "properties2": {}
        })
    );
}

#[test]
fn test_compare_shex_with_shacl() {
    let shapes = r#"
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] ;
  sh:property [ sh:path :knows ; sh:node :Person ] .
"#;
    let result = compare_with_shex(ComparisonMode::Shacl, ComparisonFormat::Turtle, shapes);
    let name = &result["equal_properties"]["http://example.org/name"];
    assert_eq!(name["description1"], name["description2"]);
    assert_eq!(result["properties1"], serde_json::json!({}));
    assert_eq!(
        result["properties2"],
        serde_json::json!({
            "http://example.org/knows": {
                "description": {
                    "iri_ref": "http://example.org/knows",
                    "value_constraint": { "Ref": "http://example.org/Person" },
                    "cardinality": { "min": 0, "max": null }
                }
            }
        })
    );
}

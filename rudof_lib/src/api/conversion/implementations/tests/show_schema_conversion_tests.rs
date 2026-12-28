use crate::{
    Rudof, RudofConfig,
    api::conversion::implementations::show_schema_conversion::show_schema_conversion,
    formats::{ConversionFormat, ConversionMode, InputSpec, ResultConversionFormat, ResultConversionMode},
};
#[cfg(feature = "dctap")]
use {prefixmap::PrefixMap, rudof_iri::IriS, shapes_converter::Tap2ShExConfig};

/// Helper: serialize conversion to string
fn serialize_conversion_to_string(
    rudof: &mut Rudof,
    schema: &InputSpec,
    input_mode: &ConversionMode,
    output_mode: &ResultConversionMode,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
) -> String {
    let mut buffer = Vec::new();

    show_schema_conversion(
        rudof,
        schema,
        None,
        None,
        input_mode,
        output_mode,
        input_format,
        output_format,
        None,
        None,
        None,
        None,
        None,
        None,
        &mut buffer,
    )
    .unwrap();

    String::from_utf8(buffer).unwrap()
}

#[test]
fn test_convert_shex_to_shex() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema_input = InputSpec::str(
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

    let serialized = serialize_conversion_to_string(
        &mut rudof,
        &schema_input,
        &ConversionMode::ShEx,
        &ResultConversionMode::ShEx,
        &ConversionFormat::ShExC,
        &ResultConversionFormat::ShExC,
    );

    assert!(serialized.contains("Person") || serialized.contains(":Person"));
    assert!(serialized.contains("schema:name") || serialized.contains("name"));

    println!("\n===== test_convert_shex_to_shex =====\n{serialized}\n============================================");
}

#[test]
fn test_convert_shex_to_sparql() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema_input = InputSpec::str(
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

    let serialized = serialize_conversion_to_string(
        &mut rudof,
        &schema_input,
        &ConversionMode::ShEx,
        &ResultConversionMode::Sparql,
        &ConversionFormat::ShExC,
        &ResultConversionFormat::Default,
    );

    // SPARQL queries typically contain SELECT, WHERE, or CONSTRUCT
    assert!(
        serialized.to_uppercase().contains("SELECT")
            || serialized.to_uppercase().contains("WHERE")
            || serialized.to_uppercase().contains("CONSTRUCT")
    );

    println!("\n===== test_convert_shex_to_sparql =====\n{serialized}\n============================================");
}

#[test]
fn test_convert_shex_to_uml_plantuml() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema_input = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string ;
    schema:knows @:Person *
}
        "#,
    );

    let serialized = serialize_conversion_to_string(
        &mut rudof,
        &schema_input,
        &ConversionMode::ShEx,
        &ResultConversionMode::Uml,
        &ConversionFormat::ShExC,
        &ResultConversionFormat::PlantUML,
    );

    // PlantUML format typically starts with @startuml
    assert!(serialized.contains("@startuml") || serialized.contains("class") || !serialized.is_empty());

    println!(
        "\n===== test_convert_shex_to_uml_plantuml =====\n{serialized}\n============================================"
    );
}

#[test]
fn test_convert_shacl_to_shacl() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema_input = InputSpec::str(
        r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://example.org/> .
@prefix schema: <http://schema.org/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:PersonShape a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [
        sh:path schema:name ;
        sh:datatype xsd:string ;
        sh:minCount 1
    ] .
        "#,
    );

    let serialized = serialize_conversion_to_string(
        &mut rudof,
        &schema_input,
        &ConversionMode::Shacl,
        &ResultConversionMode::Shacl,
        &ConversionFormat::Turtle,
        &ResultConversionFormat::Turtle,
    );

    assert!(serialized.contains("PersonShape") || serialized.contains("NodeShape"));

    println!("\n===== test_convert_shacl_to_shacl =====\n{serialized}\n============================================");
}

#[cfg(feature = "dctap")]
#[test]
fn test_convert_dctap_to_uml() {
    let tap_cfg = Tap2ShExConfig::new()
        .with_prefixmap(PrefixMap::wikidata())
        .with_base_iri(IriS::new_unchecked("http://test.com/").into());
    let mut rudof = Rudof::new(RudofConfig::default().with_tap2shex(tap_cfg));

    let schema_input = InputSpec::str(
        r#"shapeID,propertyID,mandatory,repeatable,valueDataType
:Person,schema:name,true,false,xsd:string
:Person,schema:knows,false,true,:Person
:Organization,schema:name,true,false,xsd:string"#,
    );

    let serialized = serialize_conversion_to_string(
        &mut rudof,
        &schema_input,
        &ConversionMode::Dctap,
        &ResultConversionMode::Uml,
        &ConversionFormat::Csv,
        &ResultConversionFormat::PlantUML,
    );

    // PlantUML output should contain class definitions or diagram markers
    assert!(!serialized.is_empty());

    println!("\n===== test_convert_dctap_to_uml =====\n{serialized}\n============================================");
}

#[test]
fn test_convert_with_shape_filter() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let schema_input = InputSpec::str(
        r#"
PREFIX : <http://example.org/>
PREFIX schema: <http://schema.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
    schema:name xsd:string
}

:Organization {
    schema:name xsd:string ;
    schema:member @:Person *
}
        "#,
    );

    let mut buffer = Vec::new();

    show_schema_conversion(
        &mut rudof,
        &schema_input,
        None,
        None,
        &ConversionMode::ShEx,
        &ResultConversionMode::ShEx,
        &ConversionFormat::ShExC,
        &ResultConversionFormat::ShExC,
        Some(":Person"),
        None,
        None,
        None,
        None,
        None,
        &mut buffer,
    )
    .unwrap();

    let serialized = String::from_utf8(buffer).unwrap();

    // When filtering by shape, should only show Person shape
    assert!(serialized.contains("Person"));

    println!(
        "\n===== test_convert_with_shape_filter =====\n{serialized}\n============================================"
    );
}

const PREFIXES: &str = "PREFIX : <http://example.org/>\n\
    PREFIX sh: <http://www.w3.org/ns/shacl#>\n\
    PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n";

fn convert(
    config: RudofConfig,
    schema: &str,
    (input_mode, input_format): (ConversionMode, ConversionFormat),
    (output_mode, output_format): (ResultConversionMode, ResultConversionFormat),
) -> crate::Result<String> {
    let mut buffer = Vec::new();
    show_schema_conversion(
        &mut Rudof::new(config),
        &InputSpec::str(&format!("{PREFIXES}{schema}")),
        None,
        None,
        &input_mode,
        &output_mode,
        &input_format,
        &output_format,
        None,
        None,
        None,
        None,
        None,
        None,
        &mut buffer,
    )?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

fn shex_to_shacl(schema: &str) -> crate::Result<String> {
    convert(
        RudofConfig::default(),
        schema,
        (ConversionMode::ShEx, ConversionFormat::ShExC),
        (ResultConversionMode::Shacl, ResultConversionFormat::Turtle),
    )
}

fn shacl_to_shex(config: RudofConfig, shapes: &str) -> crate::Result<String> {
    let shex = convert(
        config,
        shapes,
        (ConversionMode::Shacl, ConversionFormat::Turtle),
        (ResultConversionMode::ShEx, ResultConversionFormat::ShExC),
    )?;
    // One line without the prefixes
    let lines = shex.lines().filter(|line| !line.to_lowercase().starts_with("prefix"));
    let shex = lines.flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ");
    let shex = shex.replace("<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>", "a");
    Ok(shex.replace("EXTRA a{", "EXTRA a {"))
}

#[test]
fn test_convert_shex_to_shacl_and_back() {
    let shacl = shex_to_shacl(":Person CLOSED { :name xsd:string ; :home IRI ? ; :knows @:Person * }").unwrap();
    assert!(shacl.contains("sh:NodeShape"), "{shacl}");
    let shapes = shacl.lines().filter(|line| !line.to_lowercase().contains("prefix"));
    let shex = shacl_to_shex(RudofConfig::default(), &shapes.collect::<Vec<_>>().join("\n")).unwrap();
    assert_eq!(
        shex,
        ":Person CLOSED { :home IRI ?; :knows @:Person *; :name xsd:string }"
    );
}

#[test]
fn test_convert_value_sets_to_shacl_and_back() {
    let shacl = shex_to_shacl(":S { :p [ :a \"b\"@en 1 01 true \"1\"^^:d ] }").unwrap();
    // `convert` declares the other prefixes
    let shapes = shacl
        .lines()
        .filter(|line| !line.to_lowercase().contains("prefix") || line.contains("rdf:"));
    let shex = shacl_to_shex(RudofConfig::default(), &shapes.collect::<Vec<_>>().join("\n")).unwrap();
    for value in [":a", "\"b\"@en", "1", "01", "true", "\"1\"^^:d"] {
        assert!(
            shex.split([' ', '[', ']']).any(|token| token == value),
            "{value}: {shex}"
        );
    }
}

#[test]
fn test_convert_logical_operators_to_shacl_and_back() {
    let schema = ":S IRI AND NOT { :q . } AND { :p @:T OR { :r . } } :T BNODE OR xsd:string";
    let shacl = shex_to_shacl(schema).unwrap();
    // `convert` declares the other prefixes
    let shapes = shacl
        .lines()
        .filter(|line| !line.to_lowercase().contains("prefix") || line.contains("rdf:"));
    let shex = shacl_to_shex(RudofConfig::default(), &shapes.collect::<Vec<_>>().join("\n")).unwrap();
    assert!(
        shex.contains(":S IRI AND NOT { :q . } AND { :p @:T OR { :r . } }"),
        "{shex}"
    );
    assert!(shex.contains(":T xsd:string OR BNODE"), "{shex}");
}

#[test]
fn test_convert_shex_to_shacl_reports_unsupported_features() {
    let error = shex_to_shacl(":S { :p BNODE /x/ }").unwrap_err().to_string();
    assert!(error.contains("string facets on blank nodes"), "{error}");
}

#[test]
fn test_convert_shex_to_shacl_reports_every_group_that_shacl_cannot_represent() {
    let error = shex_to_shacl(":S { ( :p IRI ; :p LITERAL )* }\n:T { ( :q . ; :r . )+ }\n:U { :p . | :q . }")
        .unwrap_err()
        .to_string();
    for shape in ["S", "T"] {
        let expected = format!("http://example.org/{shape} has the triple expression");
        assert!(error.contains(&expected), "{error}");
    }
    assert!(!error.contains("http://example.org/U"), "{error}");
}

#[test]
fn test_repeated_properties_survive_the_conversion_to_shacl_and_back() {
    let shapes = shex_to_shacl(":S { :p IRI ; :p LITERAL {1,2} }").unwrap();
    assert!(shapes.contains("sh:qualifiedValueShape"), "{shapes}");
    let shex = shacl_to_shex(
        RudofConfig::default(),
        ":S a sh:NodeShape ;\n\
         sh:property [ sh:path :p ; sh:minCount 2 ; sh:maxCount 3 ; sh:or ( [ sh:nodeKind sh:IRI ] [ sh:nodeKind sh:Literal ] ) ] ;\n\
         sh:property [ sh:path :p ; sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1 ] ;\n\
         sh:property [ sh:path :p ; sh:qualifiedValueShape [ sh:nodeKind sh:Literal ] ; sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 2 ] .",
    )
    .unwrap();
    assert!(shex.contains(":p IRI; :p LITERAL {1,2}"), "{shex}");
}

#[test]
fn test_convert_shacl_to_shex_keeps_the_constraints() {
    let shapes = ":S a sh:NodeShape ; sh:targetNode :s ; sh:closed true ;\n\
        sh:property [ sh:path :b ; sh:nodeKind sh:IRI ; sh:name \"b\" ] ;\n\
        sh:property [ sh:path :a ; sh:class :C ; sh:maxCount 1 ] ;\n\
        sh:property [ sh:path :a ; sh:node :T ; sh:minCount 1 ] .\n\
        :T a sh:NodeShape .";
    let shex = shacl_to_shex(RudofConfig::default(), shapes).unwrap();
    assert!(
        shex.contains(
            ":S CLOSED { :a EXTRA a { a [ :C ] } AND @:T; :b IRI * // <http://www.w3.org/2000/01/rdf-schema#label> \"b\" }"
        ),
        "{shex}"
    );
}

#[test]
fn test_convert_shacl_to_shex_keeps_the_facets() {
    // The example of sh:pattern in the SHACL specification has \d, which the ShExC grammar does not have
    let shapes = ":S a sh:NodeShape ; sh:property [ sh:path :ssn ; sh:datatype xsd:string ; sh:maxCount 1 ;\n\
        sh:pattern \"^\\\\d{3}-\\\\d{2}-\\\\d{4}$\" ] ; sh:property [ sh:path :age ; sh:minInclusive 18 ] .";
    let shex = shacl_to_shex(RudofConfig::default(), shapes).unwrap();
    assert!(shex.contains(r"xsd:string /^\d{3}-\d{2}-\d{4}$/ ?"), "{shex}");
    assert!(shex.contains("MININCLUSIVE 18 *"), "{shex}");
    let shacl = shex_to_shacl(&shex).unwrap();
    assert!(shacl.contains(r#""^\\d{3}-\\d{2}-\\d{4}$""#), "{shacl}");
    assert!(shacl.contains("sh:minInclusive 18"), "{shacl}");
}

#[test]
fn test_convert_shacl_to_shex_reports_unsupported_features() {
    for (constraint, name) in [
        ("sh:equals :p", "sh:equals"),
        ("sh:or ( [ sh:uniqueLang true ] :T )", "sh:uniqueLang"),
        ("sh:property [ sh:path :p ; sh:equals :q ]", "the constraint equals"),
        (
            "sh:property [ sh:path :p ; sh:datatype xsd:string ; sh:uniqueLang true ]",
            "the constraint uniqueLang",
        ),
        ("sh:property [ sh:path ( :p :q ) ]", "the property path"),
    ] {
        let shapes = format!(":S a sh:NodeShape ; {constraint} . :T a sh:NodeShape .");
        let error = shacl_to_shex(RudofConfig::default(), &shapes).unwrap_err().to_string();
        assert!(error.contains(name), "{error}");
    }
}

#[test]
fn test_convert_shacl_to_shex_with_target_classes() {
    let config = || {
        RudofConfig::default()
            .with_shacl2shex(shapes_converter::Shacl2ShExConfig::default().with_add_target_class(true))
    };
    let shapes = ":S a sh:NodeShape ; sh:targetClass :C ; sh:property [ sh:path :p ] .";
    let shex = shacl_to_shex(config(), shapes).unwrap();
    assert_eq!(shex, ":S EXTRA a { :p . *; a [ :C ] }");

    let shapes = ":S a sh:NodeShape ; sh:property [ sh:path :p ] .";
    assert_eq!(shacl_to_shex(config(), shapes).unwrap(), ":S { :p . * }");
}

const PERSON_SHACL: &str = r#"
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:Person a sh:NodeShape ;
  sh:targetNode :alice ; sh:targetClass :Human ; sh:targetSubjectsOf :name ; sh:targetObjectsOf :knows ;
  sh:property [ sh:path :name ; sh:minCount 1 ; sh:maxCount 1 ] .
"#;

/// The nodes that do not conform, in the data `:alice`, `:bob`, `:carol`, `:dave` and `:erin`.
fn failing_nodes(rudof: &mut Rudof) -> Vec<String> {
    let results = rudof.shex_validation_results().unwrap();
    let mut nodes: Vec<String> = results
        .iter()
        .filter(|(_, _, status)| !status.is_conformant())
        .map(|(node, _, _)| node.to_string())
        .collect();
    nodes.sort();
    nodes
}

const PEOPLE: &str = r#"
PREFIX : <http://example.org/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
:Student rdfs:subClassOf :Human .
:bob a :Student .
:carol :name "Carol", "Caroline" ; :knows :dave .
:erin :age 3 .
"#;

#[test]
fn test_extract_targets_as_a_shapemap() {
    let mut rudof = Rudof::new(RudofConfig::default());
    let shapes = InputSpec::str(PERSON_SHACL);
    let mut convert = |mode: &ResultConversionMode, format: &ResultConversionFormat| {
        serialize_conversion_to_string(
            &mut rudof,
            &shapes,
            &ConversionMode::Shacl,
            mode,
            &ConversionFormat::Turtle,
            format,
        )
    };
    let schema = convert(&ResultConversionMode::ShEx, &ResultConversionFormat::ShExC);
    let shapemap = convert(&ResultConversionMode::ShapeMap, &ResultConversionFormat::Default);
    let json = convert(&ResultConversionMode::ShapeMap, &ResultConversionFormat::Json);
    assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok(), "{json}");
    // The names are complete, so the shape map does not depend on the prefixes of the data
    for part in [
        "<http://example.org/alice>@<http://example.org/Person>",
        "FOCUS <http://example.org/name> _",
        "_ <http://example.org/knows> FOCUS",
    ] {
        assert!(shapemap.contains(part), "{part}: {shapemap}");
    }

    // Another session can read both parts, and they select and reject the same nodes
    let mut other = Rudof::new(RudofConfig::default());
    let data = [InputSpec::str(PEOPLE)];
    other.load_data().with_data(&data).execute().unwrap();
    other.load_shex_schema(&InputSpec::str(&schema)).execute().unwrap();
    other.load_shapemap(&InputSpec::str(&shapemap)).execute().unwrap();
    other.validate_shex().execute().unwrap();
    let expected = ["alice", "bob", "carol", "dave"].map(|n| format!("http://example.org/{n}"));
    assert_eq!(failing_nodes(&mut other), expected);

    // The shape map stays in the session
    rudof.load_data().with_data(&data).execute().unwrap();
    rudof.validate_shex().execute().unwrap();
    assert_eq!(failing_nodes(&mut rudof), expected);
}

fn convert_with_shapemap(schema: &str, output_mode: &ResultConversionMode, shapemap: &str) -> crate::Result<String> {
    let mut rudof = Rudof::new(RudofConfig::default());
    let mut buffer = Vec::new();
    rudof
        .show_schema_conversion(
            &InputSpec::str(schema),
            &ConversionMode::ShEx,
            output_mode,
            &ConversionFormat::ShExC,
            &ResultConversionFormat::Turtle,
            &mut buffer,
        )
        .with_shapemap(&InputSpec::str(shapemap))
        .execute()?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

#[test]
fn test_convert_a_shapemap_to_targets() {
    let schema = "PREFIX : <http://example.org/>\nstart = @:Person\n:Person { :name . }";
    let shapes = convert_with_shapemap(
        schema,
        &ResultConversionMode::Shacl,
        ":alice@:Person, { FOCUS a :Human }@:Person, { FOCUS :name _ }@START, { _ :knows FOCUS }@:Person",
    )
    .unwrap();
    for target in [
        "sh:targetNode :alice",
        "sh:targetClass :Human",
        "sh:targetSubjectsOf :name",
        "sh:targetObjectsOf :knows",
    ] {
        assert!(shapes.contains(target), "{target}: {shapes}");
    }
}

#[test]
fn test_shapemaps_that_cannot_be_targets_are_errors() {
    let schema = "PREFIX : <http://example.org/>\n:Person { :name . }";
    for (mode, shapemap, message) in [
        (ResultConversionMode::Shacl, "{ FOCUS :p :o }@:Person", "node selector"),
        (ResultConversionMode::Shacl, ":alice@:Other", "http://example.org/Other"),
        (ResultConversionMode::Shacl, ":alice@", "ShapeMap"),
        // The other conversions do not use a shape map
        (ResultConversionMode::ShEx, ":alice@:Person", "shape map"),
    ] {
        let error = convert_with_shapemap(schema, &mode, shapemap).unwrap_err().to_string();
        assert!(error.contains(message), "{shapemap}: {error}");
    }
}

#[test]
fn test_targets_that_cannot_be_a_shapemap_are_errors() {
    let mut rudof = Rudof::new(RudofConfig::default());
    let shapes = InputSpec::str(
        "PREFIX : <http://example.org/>\nPREFIX sh: <http://www.w3.org/ns/shacl#>\n\
         :S a sh:NodeShape ; sh:targetWhere [ a sh:NodeShape ; sh:nodeKind sh:IRI ] .",
    );
    let mut convert = |format: ResultConversionFormat| {
        rudof
            .show_schema_conversion(
                &shapes,
                &ConversionMode::Shacl,
                &ResultConversionMode::ShapeMap,
                &ConversionFormat::Turtle,
                &format,
                &mut Vec::new(),
            )
            .execute()
            .unwrap_err()
            .to_string()
    };
    let error = convert(ResultConversionFormat::Default);
    assert!(error.contains("Cannot convert the target"), "{error}");
    let error = convert(ResultConversionFormat::Svg);
    assert!(error.contains("'svg'"), "{error}");
}

const PERSON_YAML: &str = "\
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    properties:
      ex:name: { datatype: xsd:string }
      ex:knows: { shape: ex:Person, card: 0..* }
";

/// The same schema in the language of the mode, with the formats that rudof uses by default.
fn person_in(mode: ConversionMode) -> &'static str {
    match mode {
        ConversionMode::CoShaMo => PERSON_YAML,
        ConversionMode::ShEx => {
            "PREFIX ex: <http://example.org/>\n\
             PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\
             ex:Person { ex:name xsd:string ; ex:knows @ex:Person * }"
        },
        ConversionMode::Shacl => {
            "PREFIX ex: <http://example.org/>\n\
             PREFIX sh: <http://www.w3.org/ns/shacl#>\n\
             PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\
             ex:Person a sh:NodeShape ;\n\
             sh:property [ sh:path ex:name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] ,\n\
             [ sh:path ex:knows ; sh:node ex:Person ] ."
        },
        ConversionMode::Dctap => {
            "shapeID,propertyID,mandatory,repeatable,valueDataType,valueShape\n\
             ex:Person,ex:name,TRUE,FALSE,xsd:string,\n\
             ,ex:knows,FALSE,TRUE,,ex:Person\n"
        },
        ConversionMode::RdfConfig => {
            "- Person:\n  - ex:name:\n    - name: Alice\n  - ex:knows*:\n    - knows: Person\n\
             ---\nex: <http://example.org/>\n"
        },
        // The texts do not have the links, the names and the styles that rudof writes
        ConversionMode::Uml => {
            "@startuml\n\
             ' prefix ex: <http://example.org/>\n\
             ' prefix xsd: <http://www.w3.org/2001/XMLSchema#>\n\
             class ex:Person {\n\
             ex:name xsd:string\n\
             }\n\
             ex:Person --> \"*\" ex:Person : ex:knows\n\
             @enduml\n"
        },
    }
}

fn config_with_prefix_ex() -> RudofConfig {
    #[cfg(feature = "dctap")]
    {
        let mut prefixmap = PrefixMap::new();
        for (alias, iri) in [
            ("ex", "http://example.org/"),
            ("xsd", "http://www.w3.org/2001/XMLSchema#"),
        ] {
            prefixmap.add_prefix(alias, IriS::new_unchecked(iri));
        }
        RudofConfig::default().with_tap2shex(Tap2ShExConfig::new().with_prefixmap(prefixmap))
    }
    #[cfg(not(feature = "dctap"))]
    RudofConfig::default()
}

fn convert_from(
    (input_mode, schema): (ConversionMode, &str),
    output_mode: ResultConversionMode,
    output_format: ResultConversionFormat,
) -> crate::Result<String> {
    let mut buffer = Vec::new();
    Rudof::new(config_with_prefix_ex())
        .show_schema_conversion(
            &InputSpec::str(schema),
            &input_mode,
            &output_mode,
            &input_mode.default_format(),
            &output_format,
            &mut buffer,
        )
        .with_base("http://example.org/")
        .execute()?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

/// Every language converts to every other language and back.
#[test]
fn test_convert_between_all_the_languages() {
    let mut languages = vec![
        (
            ConversionMode::CoShaMo,
            ResultConversionMode::CoShaMo,
            ResultConversionFormat::Default,
        ),
        (
            ConversionMode::ShEx,
            ResultConversionMode::ShEx,
            ResultConversionFormat::Default,
        ),
        (
            ConversionMode::Shacl,
            ResultConversionMode::Shacl,
            ResultConversionFormat::Turtle,
        ),
        (
            ConversionMode::Uml,
            ResultConversionMode::Uml,
            ResultConversionFormat::Default,
        ),
    ];
    if cfg!(feature = "dctap") {
        languages.push((
            ConversionMode::Dctap,
            ResultConversionMode::Dctap,
            ResultConversionFormat::Default,
        ));
    }
    if cfg!(feature = "rdf-config") {
        languages.push((
            ConversionMode::RdfConfig,
            ResultConversionMode::RdfConfig,
            ResultConversionFormat::Default,
        ));
    }
    let to_yaml = |mode, schema: &str| {
        convert_from(
            (mode, schema),
            ResultConversionMode::CoShaMo,
            ResultConversionFormat::Yaml,
        )
        .unwrap()
        .replace("card: '*'", "card: 0..*")
    };
    let shapes = |yaml: String| yaml.split_once("shapes:").map(|(_, shapes)| shapes.to_owned()).unwrap();
    let expected = shapes(to_yaml(ConversionMode::CoShaMo, PERSON_YAML));
    for (from, _, _) in &languages {
        for (to, output_mode, output_format) in &languages {
            let result = convert_from((*from, person_in(*from)), *output_mode, *output_format).unwrap();
            let shapes = shapes(to_yaml(*to, &result));
            // rdf-config adds annotations at the end of the line
            for line in expected.lines().map(|line| line.trim_end_matches(" }")) {
                assert!(
                    shapes.contains(line),
                    "{from} to {to}: '{line}' is not in\n{shapes}\n{result}"
                );
            }
        }
    }
}

#[test]
fn test_convert_coshamo_to_the_other_outputs() {
    let convert = |mode, format| convert_from((ConversionMode::CoShaMo, PERSON_YAML), mode, format);
    let uml = convert(ResultConversionMode::Uml, ResultConversionFormat::PlantUML).unwrap();
    assert!(uml.contains("@startuml") && uml.contains("ex:Person"), "{uml}");
    let sparql = convert(ResultConversionMode::Sparql, ResultConversionFormat::Default).unwrap();
    assert!(sparql.contains("SELECT"), "{sparql}");

    let yaml = "prefixes: { ex: http://example.org/ }\n\
                shapes: { ex:S: { targetClass: [ex:C], properties: { ex:p: {} } } }";
    let shapemap = convert_from(
        (ConversionMode::CoShaMo, yaml),
        ResultConversionMode::ShapeMap,
        ResultConversionFormat::Default,
    )
    .unwrap();
    assert!(shapemap.contains("@<http://example.org/S>"), "{shapemap}");
}

#[test]
fn test_the_errors_of_the_conversions_through_coshamo() {
    for (from, schema, to, format, message) in [
        (
            ConversionMode::ShEx,
            "PREFIX : <http://example.org/>\n:S CLOSED { :p . }",
            ResultConversionMode::Dctap,
            ResultConversionFormat::Csv,
            if cfg!(feature = "dctap") {
                "DCTAP"
            } else {
                "Unsupported"
            },
        ),
        (
            ConversionMode::ShEx,
            "PREFIX : <http://example.org/>\n:S { :p [ 1 2 ] }",
            ResultConversionMode::RdfConfig,
            ResultConversionFormat::Default,
            if cfg!(feature = "rdf-config") {
                "The model has no conversion to rdf-config: http://example.org/S has the constraint [ 1 2 ]"
            } else {
                "Unsupported"
            },
        ),
        (
            ConversionMode::ShEx,
            person_in(ConversionMode::ShEx),
            ResultConversionMode::ShapeMap,
            ResultConversionFormat::Default,
            "from 'shex' to 'shapemap'",
        ),
        (
            ConversionMode::CoShaMo,
            "shapes: [",
            ResultConversionMode::ShEx,
            ResultConversionFormat::ShExC,
            "from 'coshamo' to 'shex'",
        ),
        (
            ConversionMode::CoShaMo,
            PERSON_YAML,
            ResultConversionMode::CoShaMo,
            ResultConversionFormat::Turtle,
            "'yaml'",
        ),
    ] {
        let error = convert_from((from, schema), to, format).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[cfg(feature = "rdf-config")]
#[test]
fn test_rdf_config_files_have_their_prefixes_in_another_file() {
    let dir = tempfile::tempdir().unwrap();
    let model = "- Person:\n    - a: ex:Person\n    - ex:name:\n        - name: Alice\n";
    let prefixes = "ex: <http://example.org/>\nxsd: <http://www.w3.org/2001/XMLSchema#>\n";
    std::fs::write(dir.path().join("model.yaml"), model).unwrap();
    let convert = |output_mode, output_format, output_folder: Option<&std::path::Path>| {
        let mut buffer = Vec::new();
        let mut rudof = Rudof::new(RudofConfig::default());
        let source = InputSpec::path(dir.path().join("model.yaml"));
        let mut conversion = rudof
            .show_schema_conversion(
                &source,
                &ConversionMode::RdfConfig,
                &output_mode,
                &ConversionFormat::Yaml,
                &output_format,
                &mut buffer,
            )
            .with_base("http://example.org/");
        if let Some(folder) = output_folder {
            conversion = conversion.with_output_folder(folder);
        }
        conversion.execute()?;
        crate::Result::Ok(String::from_utf8(buffer).unwrap())
    };
    let to_shex = || convert(ResultConversionMode::ShEx, ResultConversionFormat::ShExC, None);
    let error = to_shex().unwrap_err().to_string();
    assert!(error.contains("ex:Person") && error.contains("prefix.yaml"), "{error}");

    std::fs::write(dir.path().join("prefix.yaml"), prefixes).unwrap();
    let shex = to_shex().unwrap();
    assert!(shex.contains("[ ex:Person ]"), "{shex}");
    let shapemap = convert(ResultConversionMode::ShapeMap, ResultConversionFormat::Default, None).unwrap();
    assert!(shapemap.contains("@<http://example.org/Person>"), "{shapemap}");

    let folder = dir.path().join("new/folder");
    let output = convert(
        ResultConversionMode::RdfConfig,
        ResultConversionFormat::Yaml,
        Some(&folder),
    );
    assert_eq!(output.unwrap(), "");
    let read = |name| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(read("model.yaml"), model);
    assert_eq!(read("prefix.yaml"), prefixes);

    std::fs::write(dir.path().join("prefix.yaml"), "- ex").unwrap();
    let error = to_shex().unwrap_err().to_string();
    assert!(error.contains("Invalid rdf-config prefixes"), "{error}");
    let error = convert(ResultConversionMode::RdfConfig, ResultConversionFormat::Turtle, None);
    let error = error.unwrap_err().to_string();
    assert!(error.contains("'yaml'"), "{error}");
}

#[test]
fn test_names_of_the_conversion_formats() {
    // The command line uses both names
    for name in ["uml", "plantuml"] {
        assert_eq!(
            name.parse::<ResultConversionFormat>().unwrap(),
            ResultConversionFormat::PlantUML
        );
    }
}

#[test]
fn test_the_errors_of_the_conversions_from_uml() {
    let convert = |diagram: &str, format| {
        let mut buffer = Vec::new();
        Rudof::new(RudofConfig::default())
            .show_schema_conversion(
                &InputSpec::str(diagram),
                &ConversionMode::Uml,
                &ResultConversionMode::CoShaMo,
                &format,
                &ResultConversionFormat::Default,
                &mut buffer,
            )
            .execute()
            .unwrap_err()
            .to_string()
    };
    let error = convert("@startuml\n@enduml\n", ConversionFormat::Yaml);
    assert!(error.contains("'yaml'") && error.contains("'plantuml'"), "{error}");
    let error = convert("@startuml\nactor User\n@enduml\n", ConversionFormat::PlantUML);
    assert!(error.contains("actor User"), "{error}");
    let error = convert("@startuml\nclass ex:S {\n}\n@enduml\n", ConversionFormat::PlantUML);
    assert!(error.contains("ex:S"), "{error}");
}

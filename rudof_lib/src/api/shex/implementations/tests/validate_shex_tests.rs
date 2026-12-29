use crate::{
    Rudof, RudofConfig,
    api::data::implementations::load_data,
    api::shex::implementations::load_shapemap::load_shapemap,
    api::shex::implementations::load_shex_schema::load_shex_schema,
    api::shex::implementations::serialize_shex_validation_results::serialize_shex_validation_results,
    api::shex::implementations::validate_shex::validate_shex,
    formats::{
        DataFormat, InputSpec, ResultShExValidationFormat, ShExDetailsLayout, ShExFormat, ShExValidationSortByMode,
        ShapeMapFormat,
    },
};
use regex::Regex;
use rudof_rdf::rdf_impl::EndpointStrategy;
//use std::str::FromStr;

/// Helper: serialize validation results to string
fn serialize_validation_results_to_string(
    rudof: &mut Rudof,
    sort_order: Option<ShExValidationSortByMode>,
    format: Option<ResultShExValidationFormat>,
) -> String {
    let mut buffer = Vec::new();

    serialize_shex_validation_results(rudof, sort_order.as_ref(), format.as_ref(), None, &mut buffer).unwrap();

    String::from_utf8(buffer).unwrap()
}

#[test]
fn test_validate_shex_success() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Load RDF data
    let data = InputSpec::str(
        r#"
            <alice> <name> "Alice" ;
                <age> 30 .
        "#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        Some("http://example.org/"),
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    // Load ShEx schema
    let schema = InputSpec::str(
        r#"PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           <PersonShape> {
             <name> xsd:string ;
             <age> xsd:integer
           }"#,
    );

    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://example.org/"),
        None,
    )
    .unwrap();

    // Load ShapeMap
    let shapemap = InputSpec::str(r#"<alice>@<PersonShape>"#);

    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://example.org/"),
        Some("http://example.org/"),
    )
    .unwrap();

    // Validate
    validate_shex(&mut rudof, None, None, None).unwrap();

    assert!(rudof.shex_validation_results.is_some());

    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Compact));

    let re = Regex::new(r"(?m)^│\s+Node\s+│\s+Shape\s+│\s+Status\s+│$").unwrap();

    assert!(re.is_match(&serialized));

    println!("\n===== test_validate_shex_success =====\n{serialized}============================================");
}

#[test]
fn test_validate_shex_no_data_error() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Try to validate without data
    let result = validate_shex(&mut rudof, None, None, None);

    assert!(result.is_err());
}

#[test]
fn test_validate_shex_no_schema_error() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Load data but no schema
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    // Try to validate without schema
    let result = validate_shex(&mut rudof, None, None, None);

    assert!(result.is_err());
}

#[test]
fn test_validate_shex_no_shapemap_error() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Load data and schema but no shapemap
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape { ex:name xsd:string }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    // Try to validate without shapemap
    let result = validate_shex(&mut rudof, None, None, None);

    assert!(result.is_err());
}

#[test]
fn test_validate_shex_validation_failure() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Load RDF data that doesn't conform to schema
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ;
                    ex:age "not an integer" ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    // Load ShEx schema expecting integer
    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    // Load ShapeMap
    let shapemap = InputSpec::str(r#"ex:alice@ex:PersonShape"#);

    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    // Validate - should succeed but with validation failure result
    validate_shex(&mut rudof, None, None, None).unwrap();

    assert!(rudof.shex_validation_results.is_some());

    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Compact));

    println!(
        "\n===== test_validate_shex_validation_failure =====\n{serialized}============================================"
    );
}

#[test]
fn test_serialize_validation_results_compact() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Setup and validate
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ;
                    ex:age 30 ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    let shapemap = InputSpec::str(r#"ex:alice@ex:PersonShape"#);

    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();

    // Test compact format
    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Compact));

    let re = Regex::new(r"(?m)^│\s+Node\s+│\s+Shape\s+│\s+Status\s+│$").unwrap();

    assert!(re.is_match(&serialized));

    println!(
        "\n===== test_serialize_validation_results_compact =====\n{serialized}============================================"
    );
}

#[test]
fn test_serialize_validation_results_json() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Setup and validate
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ;
                    ex:age 30 ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    let shapemap = InputSpec::str(r#"ex:alice@ex:PersonShape"#);

    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();

    // Test JSON format
    let serialized = serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Json));

    assert!(serialized.contains('{'));
    assert!(serialized.contains('}'));

    println!(
        "\n===== test_serialize_validation_results_json =====\n{serialized}============================================"
    );
}

#[test]
fn test_serialize_validation_results_csv() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Setup and validate
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ;
                    ex:age 30 ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    let shapemap = InputSpec::str(r#"ex:alice@ex:PersonShape"#);

    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();

    // Test CSV format
    let serialized = serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Csv));

    // CSV should have comma-separated values
    assert!(serialized.contains(','));

    println!(
        "\n===== test_serialize_validation_results_csv =====\n{serialized}============================================"
    );
}

#[test]
fn test_serialize_validation_results_details() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Setup and validate
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ;
                    ex:age 30 ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    let shapemap = InputSpec::str(r#"ex:alice@ex:PersonShape"#);

    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();

    // Test details format
    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Details));

    let re = Regex::new(r"(?m)^│\s+Node\s+│\s+Shape\s+│\s+Status\s+│\s+Summary\s+│$").unwrap();

    assert!(re.is_match(&serialized));

    println!(
        "\n===== test_serialize_validation_results_details =====\n{serialized}============================================"
    );
}

#[test]
fn test_serialize_validation_results_no_results_error() {
    let rudof = Rudof::new(RudofConfig::default());

    let mut buffer = Vec::new();

    let result = serialize_shex_validation_results(
        &rudof,
        None,
        Some(&ResultShExValidationFormat::Compact),
        None,
        &mut buffer,
    );

    assert!(result.is_err());
}

/// A rudof that has validated `ex:alice`, who has no `ex:age`, against `ex:PersonShape`, and the
/// results in the `details` format with `layout`.
fn details_of_alice_without_age(layout: ShExDetailsLayout) -> String {
    let mut rudof = Rudof::new(RudofConfig::default());
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ."#,
    );
    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();
    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );
    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();
    let shapemap = InputSpec::str(r#"ex:alice@ex:PersonShape"#);
    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();
    validate_shex(&mut rudof, None, None, None).unwrap();

    let mut buffer = Vec::new();
    serialize_shex_validation_results(
        &rudof,
        None,
        Some(&ResultShExValidationFormat::Details),
        Some(&layout),
        &mut buffer,
    )
    .unwrap();
    String::from_utf8(buffer).unwrap()
}

#[test]
fn test_serialize_validation_results_details_below_the_table() {
    let serialized = details_of_alice_without_age(ShExDetailsLayout::Below);
    let header = Regex::new(r"(?m)^│\s+Node\s+│\s+Shape\s+│\s+Status\s+│\s+Summary\s+│$").unwrap();
    assert!(header.is_match(&serialized), "{serialized}");
    // The details are written below the table, each in one line, with the ShExPath whole.
    assert!(
        serialized.contains("\n  ex:alice does not conform to ex:PersonShape"),
        "{serialized}"
    );
    assert!(serialized.contains("@ex:PersonShape~ex:age"), "{serialized}");
}

#[test]
fn test_serialize_validation_results_details_in_the_table() {
    let serialized = details_of_alice_without_age(ShExDetailsLayout::Table);
    let header = Regex::new(r"(?m)^│\s+Node\s+│\s+Shape\s+│\s+Status\s+│\s+Details\s+│$").unwrap();
    assert!(header.is_match(&serialized), "{serialized}");
    // Nothing is written below the table: it ends the output.
    assert!(serialized.trim_end().ends_with('╯'), "{serialized}");
}

#[test]
fn test_validate_shex_multiple_nodes() {
    let mut rudof = Rudof::new(RudofConfig::default());

    // Load RDF data with multiple nodes
    let data = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           ex:alice ex:name "Alice" ;
                    ex:age 30 .
           ex:bob ex:name "Bob" ;
                  ex:age 25 ."#,
    );

    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    // Load ShEx schema
    let schema = InputSpec::str(
        r#"PREFIX ex: <http://example.org/>
           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
           ex:PersonShape {
             ex:name xsd:string ;
             ex:age xsd:integer
           }"#,
    );

    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    // Load ShapeMap with multiple associations
    let shapemap = InputSpec::str(
        r#"ex:alice@ex:PersonShape,
           ex:bob@ex:PersonShape"#,
    );

    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    // Validate
    validate_shex(&mut rudof, None, None, None).unwrap();

    assert!(rudof.shex_validation_results.is_some());

    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Compact));

    let re = Regex::new(r"(?m)^│\s+Node\s+│\s+Shape\s+│\s+Status\s+│$").unwrap();

    assert!(re.is_match(&serialized));

    println!(
        "\n===== test_validate_shex_multiple_nodes =====\n{serialized}============================================"
    );
}

/// Regression test for the IRI-pattern bug triggered by `--base-schema`/`--base-data`.
#[test]
fn test_validate_shex_iri_pattern_with_base_schema() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let data = InputSpec::str(
        r#"PREFIX ex: <http://a.example/>
           ex:n1 ex:p1 "ab"^^ex:dt1 ."#,
    );
    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        Some("http://a.example/"),
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"<http://a.example/S1> IRI /^https?:\/\// {
             <http://a.example/p1> <http://a.example/dt1>
           }"#,
    );
    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://a.example/"),
        None,
    )
    .unwrap();

    let shapemap = InputSpec::str(r#"<http://a.example/n1>@<http://a.example/S1>"#);
    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://a.example/"),
        Some("http://a.example/"),
    )
    .unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();
    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Compact));
    assert!(
        serialized.contains("OK"),
        "Expected OK status (pattern ^https?:// must match full IRI even when base is set). Got:\n{serialized}",
    );
    assert!(!serialized.contains("FAIL"), "Got unexpected FAIL:\n{serialized}");
}

/// Regression test for the ShapeMap parser rejecting `_:label` as a focus node.
#[test]
fn test_validate_shex_bnode_focus_in_shapemap() {
    let mut rudof = Rudof::new(RudofConfig::default());

    let data = InputSpec::str(r#"_:abcd <http://a.example/p1> <http://a.example/o1> ."#);
    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();

    let schema = InputSpec::str(
        r#"<http://a.example/S1> IRI {
             <http://a.example/p1> .
           }"#,
    );
    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();

    let shapemap = InputSpec::str(r#"_:abcd@<http://a.example/S1>"#);
    load_shapemap(&mut rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();
    let serialized =
        serialize_validation_results_to_string(&mut rudof, None, Some(ResultShExValidationFormat::Compact));
    assert!(
        serialized.contains("_:abcd"),
        "Expected focus _:abcd to appear in results:\n{serialized}",
    );
    assert!(
        serialized.contains("FAIL"),
        "Expected FAIL (BNode focus against IRI shape):\n{serialized}",
    );
}

/// A SPARQL endpoint on a local port answering every query with
/// `<http://example.org/nI> <http://example.org/p> "I"` for each node `nI`
/// (`I` < 100) the query mentions. Returns its URL.
#[cfg(not(target_family = "wasm"))]
fn serve_mock_endpoint() -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                line.clear();
            }
            let target = request_line.split_whitespace().nth(1).unwrap();
            let url = url::Url::parse(&format!("http://localhost{target}")).unwrap();
            let query: String = url
                .query_pairs()
                .find(|(k, _)| k == "query")
                .map(|(_, v)| v.into_owned())
                .unwrap();
            let bindings: Vec<String> = (0..100)
                .filter(|i| query.contains(&format!("<http://example.org/n{i}>")))
                .map(|i| {
                    format!(
                        r#"{{"s":{{"type":"uri","value":"http://example.org/n{i}"}},"p":{{"type":"uri","value":"http://example.org/p"}},"o":{{"type":"literal","value":"{i}"}}}}"#
                    )
                })
                .collect();
            let body = format!(
                r#"{{"head":{{"vars":["s","p","o"]}},"results":{{"bindings":[{}]}}}}"#,
                bindings.join(",")
            );
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/sparql-results+json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    format!("http://{addr}/sparql")
}

/// Validates `n0`..`n4` (conformant) and `n200` (no `p`, so non-conformant)
/// against a mock endpoint, returning the number of requests it took.
#[cfg(not(target_family = "wasm"))]
fn validate_shapemap_against_mock_endpoint(limits: rudof_rdf::rdf_core::EndpointLimits) -> u64 {
    let url = serve_mock_endpoint();
    let mut rudof = Rudof::new(RudofConfig::default());
    rudof
        .load_data()
        .with_endpoint(&url)
        .with_endpoint_limits(limits)
        .execute()
        .unwrap();
    let schema = InputSpec::str("<S> { <p> . }");
    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://example.org/"),
        None,
    )
    .unwrap();
    let shapemap = InputSpec::str("<n0>@<S>, <n1>@<S>, <n2>@<S>, <n3>@<S>, <n4>@<S>, <n200>@<S>");
    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://example.org/"),
        Some("http://example.org/"),
    )
    .unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();

    let results = rudof.shex_validation_results.as_ref().unwrap();
    let mut seen = 0;
    for (node, _, status) in results.iter() {
        seen += 1;
        if node.to_string().contains("n200") {
            assert!(status.is_non_conformant(), "{node}: {status:?}");
        } else {
            assert!(status.is_conformant(), "{node}: {status:?}");
        }
    }
    assert_eq!(seen, 6);
    rudof.endpoint_request_count()
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn test_validate_shex_endpoint_batches_shapemap_nodes() {
    let requests = validate_shapemap_against_mock_endpoint(Default::default());
    assert_eq!(requests, 1);
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn test_validate_shex_endpoint_without_batching() {
    let requests = validate_shapemap_against_mock_endpoint(
        rudof_rdf::rdf_core::EndpointLimits::default().with_max_nodes_per_query(Some(1)),
    );
    assert_eq!(requests, 6);
}

/// A SPARQL endpoint on a local port answering every query with the `triples`
/// (IRIs) whose subject and predicate the query mentions. Returns its URL.
#[cfg(not(target_family = "wasm"))]
fn serve_triples_endpoint(triples: Vec<(String, String, String)>) -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                line.clear();
            }
            let target = request_line.split_whitespace().nth(1).unwrap();
            let url = url::Url::parse(&format!("http://localhost{target}")).unwrap();
            let query: String = url
                .query_pairs()
                .find(|(k, _)| k == "query")
                .map(|(_, v)| v.into_owned())
                .unwrap();
            let bindings: Vec<String> = triples
                .iter()
                .filter(|(s, p, _)| query.contains(&format!("<{s}>")) && query.contains(&format!("<{p}>")))
                .map(|(s, p, o)| {
                    format!(
                        r#"{{"s":{{"type":"uri","value":"{s}"}},"p":{{"type":"uri","value":"{p}"}},"o":{{"type":"uri","value":"{o}"}}}}"#
                    )
                })
                .collect();
            let body = format!(
                r#"{{"head":{{"vars":["s","p","o"]}},"results":{{"bindings":[{}]}}}}"#,
                bindings.join(",")
            );
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/sparql-results+json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    format!("http://{addr}/sparql")
}

/// Validates `<q42>@shape` against a mock endpoint where `<q42> <p31> <q5>` and
/// `<q5>` has a tree of 39 superclasses (`<p279>`), returning whether it
/// conforms and the number of requests it took.
#[cfg(not(target_family = "wasm"))]
fn validate_instance_of_class_with_superclasses(shape: &str) -> (bool, u64) {
    let ex = |local: &str| format!("http://example.org/{local}");
    let mut triples = vec![(ex("q42"), ex("p31"), ex("q5"))];
    let mut level = vec![ex("q5")];
    for _ in 0..3 {
        let mut next = Vec::new();
        for class in &level {
            for i in 0..3 {
                let superclass = format!("{class}_{i}");
                triples.push((class.clone(), ex("p279"), superclass.clone()));
                next.push(superclass);
            }
        }
        level = next;
    }
    let url = serve_triples_endpoint(triples);
    let mut rudof = Rudof::new(RudofConfig::default());
    rudof
        .load_data()
        .with_endpoint(&url)
        .with_endpoint_limits(rudof_rdf::rdf_core::EndpointLimits::default().with_min_request_interval_ms(Some(0)))
        .execute()
        .unwrap();
    let schema = InputSpec::str(
        "<Person1> EXTRA <p31> { <p31> @<Human> }
         <Human> [ <q5> ]
         <Person2> EXTRA <p31> { <p31> @<HumanOrSubclass> }
         <HumanOrSubclass> [ <q5> ] OR EXTRA <p279> { <p279> @<HumanOrSubclass> + }",
    );
    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://example.org/"),
        None,
    )
    .unwrap();
    let shapemap = InputSpec::str(&format!("<q42>@<{shape}>"));
    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://example.org/"),
        Some("http://example.org/"),
    )
    .unwrap();

    validate_shex(&mut rudof, None, None, None).unwrap();

    let results = rudof.shex_validation_results.as_ref().unwrap();
    let (_, _, status) = results.iter().next().unwrap();
    (status.is_conformant(), rudof.endpoint_request_count())
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn test_validate_shex_endpoint_or_does_not_follow_the_branch_it_does_not_need() {
    assert_eq!(validate_instance_of_class_with_superclasses("Person1"), (true, 1));
    // <q5> is in [ <q5> ]: its superclasses are never asked for.
    assert_eq!(validate_instance_of_class_with_superclasses("Person2"), (true, 1));
}

#[test]
fn test_validate_shex_read_sink_is_removed_after_the_run() {
    use rudof_rdf::rdf_impl::OxigraphInMemory;
    use rudof_rdf_sink::TriplesSink;
    use rudof_rdf_sink::{GraphSink, RdfSink};
    use std::sync::{Arc, Mutex};

    let mut rudof = Rudof::new(RudofConfig::default());
    let data = InputSpec::str(r#"<alice> <name> "Alice" ; <age> 30 ."#);
    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        Some("http://example.org/"),
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();
    let schema = InputSpec::str(r#"<PersonShape> { <name> . ; <age> . }"#);
    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://example.org/"),
        None,
    )
    .unwrap();
    let shapemap = InputSpec::str(r#"<alice>@<PersonShape>"#);
    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://example.org/"),
        Some("http://example.org/"),
    )
    .unwrap();

    let sink = Arc::new(Mutex::new(GraphSink::new(OxigraphInMemory::new())));
    validate_shex(&mut rudof, Some(TriplesSink::new(sink.clone())), None, None).unwrap();
    assert_eq!(sink.lock().unwrap().report().triples, 2);

    validate_shex(&mut rudof, None, None, None).unwrap();
    assert_eq!(sink.lock().unwrap().report().triples, 2);
}

/// Issue #957: the valid sink gets only the triples of the conformant pairs,
/// the read sink every triple the validation read.
#[test]
fn test_validate_shex_valid_sink_keeps_only_the_valid_triples() {
    use rudof_rdf::rdf_impl::OxigraphInMemory;
    use rudof_rdf_sink::TriplesSink;
    use rudof_rdf_sink::{GraphSink, RdfSink};
    use std::sync::{Arc, Mutex};

    let mut rudof = Rudof::new(RudofConfig::default());
    let data = InputSpec::str(
        r#"<alice> <name> "Alice" ; <email> "alice@example.org" .
           <bob> <name> "Robert", "Bob" ; <email> "bob@example.org" ."#,
    );
    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        Some("http://example.org/"),
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();
    let schema = InputSpec::str(
        r#"prefix xsd: <http://www.w3.org/2001/XMLSchema#>
           <Person> { <name> xsd:string }"#,
    );
    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://example.org/"),
        None,
    )
    .unwrap();
    let shapemap = InputSpec::str(r#"<alice>@<Person>, <bob>@<Person>"#);
    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://example.org/"),
        Some("http://example.org/"),
    )
    .unwrap();

    let read = Arc::new(Mutex::new(GraphSink::new(OxigraphInMemory::new())));
    let valid = Arc::new(Mutex::new(GraphSink::new(OxigraphInMemory::new())));
    let invalid = Arc::new(Mutex::new(GraphSink::new(OxigraphInMemory::new())));
    validate_shex(
        &mut rudof,
        Some(TriplesSink::new(read.clone())),
        Some(TriplesSink::new(valid.clone())),
        Some(TriplesSink::new(invalid.clone())),
    )
    .unwrap();
    let triples = |sink: &Arc<Mutex<GraphSink>>| {
        let mut ts: Vec<String> = sink.lock().unwrap().graph().quads().map(|q| q.to_string()).collect();
        ts.sort();
        ts
    };
    assert_eq!(
        triples(&valid),
        vec![r#"<http://example.org/alice> <http://example.org/name> "Alice""#]
    );
    assert_eq!(
        triples(&invalid),
        vec![
            r#"<http://example.org/bob> <http://example.org/name> "Bob""#,
            r#"<http://example.org/bob> <http://example.org/name> "Robert""#,
        ]
    );
    assert_eq!(triples(&read).len(), 3);

    // Removed after the run, as the read sink is.
    validate_shex(&mut rudof, None, None, None).unwrap();
    assert_eq!(valid.lock().unwrap().report().triples, 1);
}

/// The read, valid and invalid sinks against a SPARQL endpoint, Wikidata style:
/// a named endpoint with its own prefix map, `wdt:P31` values and an `EXTRA`
/// predicate. `wd:Q42` conforms through `wd:Q5`; `wd:Q7` does not.
#[cfg(not(target_family = "wasm"))]
#[test]
fn test_validate_shex_sinks_against_an_endpoint() {
    use rudof_rdf::rdf_core::BuildRDF;
    use rudof_rdf::rdf_impl::OxigraphInMemory;
    use rudof_rdf_sink::{GraphSink, TriplesSink};
    use std::str::FromStr;
    use std::sync::{Arc, Mutex};

    let wd = |local: &str| format!("http://www.wikidata.org/entity/{local}");
    let p31 = "http://www.wikidata.org/prop/direct/P31".to_owned();
    let url = serve_triples_endpoint(vec![
        (wd("Q42"), p31.clone(), wd("Q5")),
        (wd("Q42"), p31.clone(), wd("Q999")),
        (wd("Q7"), p31.clone(), wd("Q999")),
    ]);
    let config = RudofConfig::from_str(&format!(
        r#"
[rdf.endpoints.mockdata]
name = "MockData"
query_url = "{url}"

[rdf.endpoints.mockdata.prefixmap]
wd = "http://www.wikidata.org/entity/"
wdt = "http://www.wikidata.org/prop/direct/"
"#
    ))
    .unwrap();
    let mut rudof = Rudof::new(config);
    rudof
        .load_data()
        .with_endpoint("mockdata")
        .with_endpoint_limits(rudof_rdf::rdf_core::EndpointLimits::default().with_min_request_interval_ms(Some(0)))
        .execute()
        .unwrap();
    let schema = InputSpec::str(
        r#"prefix wd: <http://www.wikidata.org/entity/>
           prefix wdt: <http://www.wikidata.org/prop/direct/>
           <Human> EXTRA wdt:P31 { wdt:P31 [ wd:Q5 ] }"#,
    );
    load_shex_schema(
        &mut rudof,
        &schema,
        Some(&ShExFormat::ShExC),
        Some("http://example.org/"),
        None,
    )
    .unwrap();
    let shapemap =
        InputSpec::str("<http://www.wikidata.org/entity/Q42>@<Human>, <http://www.wikidata.org/entity/Q7>@<Human>");
    load_shapemap(
        &mut rudof,
        &shapemap,
        Some(&ShapeMapFormat::Compact),
        Some("http://example.org/"),
        Some("http://example.org/"),
    )
    .unwrap();

    let new_sink = || Arc::new(Mutex::new(GraphSink::new(OxigraphInMemory::new())));
    let (read, valid, invalid) = (new_sink(), new_sink(), new_sink());
    validate_shex(
        &mut rudof,
        Some(TriplesSink::new(read.clone())),
        Some(TriplesSink::new(valid.clone())),
        Some(TriplesSink::new(invalid.clone())),
    )
    .unwrap();

    let triples = |sink: &Arc<Mutex<GraphSink>>| {
        let mut ts: Vec<String> = sink.lock().unwrap().graph().quads().map(|q| q.to_string()).collect();
        ts.sort();
        ts
    };
    let triple = |s: &str, o: &str| format!("<{}> <{p31}> <{}>", wd(s), wd(o));
    assert_eq!(triples(&valid), vec![triple("Q42", "Q5")]);
    assert_eq!(triples(&invalid), vec![triple("Q42", "Q999"), triple("Q7", "Q999")]);
    assert_eq!(triples(&read).len(), 3);

    // The endpoint's prefixes reach the sinks, so their Turtle uses them.
    let mut turtle = Vec::new();
    valid
        .lock()
        .unwrap()
        .graph()
        .serialize(&rudof_rdf::rdf_core::RDFFormat::Turtle, &mut turtle)
        .unwrap();
    let turtle = String::from_utf8(turtle).unwrap();
    assert!(turtle.contains("wd:Q42 wdt:P31 wd:Q5"), "{turtle}");
}

#[test]
fn a_shape_map_selects_triple_terms_and_reifiers() {
    let mut rudof = Rudof::new(RudofConfig::default());
    let data = InputSpec::str(
        r#"PREFIX : <http://example.org/>
           PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
           :r1 rdf:reifies <<( :a :p :b )>> .
           :r2 rdf:reifies <<( :c :p "x"@ar--rtl )>> .
           :r3 rdf:reifies <<( :a :q :b )>> .
           :r4 rdf:reifies <<( :a :r _:n )>> . :a :s _:n ."#,
    );
    load_data(
        &mut rudof,
        Some(&[data]),
        Some(&DataFormat::Turtle),
        None,
        None,
        None,
        None,
        None,
        EndpointStrategy::default(),
    )
    .unwrap();
    let schema = InputSpec::str("PREFIX : <http://example.org/> :S { }");
    load_shex_schema(&mut rudof, &schema, Some(&ShExFormat::ShExC), None, None).unwrap();
    // A triple pattern can have a label of a blank node that a result shows
    let blank = {
        let selected = selected_nodes(&mut rudof, "{ :a :s FOCUS }");
        selected[0].clone()
    };

    let reifies_blank = format!("{{ FOCUS rdf:reifies <<( :a :r {blank} )>> }}");
    for (selector, expected) in [
        ("<<( :a :p :b )>>", vec!["<<( :a :p :b )>>"]),
        ("<<( _:x :p :b )>>", vec!["<<( _:x :p :b )>>"]),
        ("{ FOCUS rdf:reifies <<( _ :p _ )>> }", vec![":r1", ":r2"]),
        ("{ FOCUS rdf:reifies <<( :a :p :b )>> }", vec![":r1"]),
        ("{ FOCUS rdf:reifies <<( _ :p \"x\"@ar--rtl )>> }", vec![":r2"]),
        ("{ FOCUS rdf:reifies <<( _ :p \"x\"@ar--ltr )>> }", vec![]),
        (reifies_blank.as_str(), vec![":r4"]),
        ("{ FOCUS rdf:reifies <<( :a :r _:other )>> }", vec![]),
        ("{ :r1 rdf:reifies FOCUS }", vec!["<<( :a :p :b )>>"]),
    ] {
        assert_eq!(selected_nodes(&mut rudof, selector), expected, "{selector}");
    }
}

fn selected_nodes(rudof: &mut Rudof, selector: &str) -> Vec<String> {
    let shapemap = InputSpec::str(&format!("{selector}@:S"));
    load_shapemap(rudof, &shapemap, Some(&ShapeMapFormat::Compact), None, None).unwrap();
    validate_shex(rudof, None, None, None).unwrap();
    let results = rudof.shex_validation_results.as_ref().unwrap();
    let mut nodes: Vec<String> = results
        .iter()
        .map(|(node, _, _)| node.show_qualified(results.nodes_prefixmap()))
        .collect();
    nodes.sort();
    nodes
}

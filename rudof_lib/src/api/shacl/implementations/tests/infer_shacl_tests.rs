use crate::{
    Rudof, RudofConfig,
    api::shacl::implementations::infer_shacl::infer_shacl,
    formats::{DataFormat, InputSpec, ResultDataFormat, ShaclFormat},
    types::GraphSink,
};
use rudof_config::TomlConfig;
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;

const DATA: &str = r"
    PREFIX : <http://example.org/>
    :r1 a :Rectangle ; :width 3 ; :height 4 .
    :r2 a :Rectangle ; :width 2 ; :height 2 .
";

const SHAPES: &str = r#"
    PREFIX : <http://example.org/>
    PREFIX sh: <http://www.w3.org/ns/shacl#>
    : sh:declare [ sh:prefix "" ; sh:namespace "http://example.org/" ] .

    :RectangleShape a sh:NodeShape ;
      sh:targetClass :Rectangle ;
      sh:rule :AreaRule , :SquareRule .

    :AreaRule a sh:SPARQLRule ;
      sh:prefixes : ;
      sh:construct """
        CONSTRUCT { $this :area ?area }
        WHERE { $this :width ?w ; :height ?h . BIND (?w * ?h AS ?area) }
      """ .

    :SquareRule a sh:TripleRule ;
      sh:predicate <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> ;
      sh:object :Square ;
      sh:condition [ sh:property [ sh:path :width ; sh:equals :height ] ] .

    :Squares a sh:RuleSet ; sh:hasRule :SquareRule .
"#;

fn rudof_with(data: &str, shapes: &str) -> Rudof {
    rudof_with_config(RudofConfig::default(), data, shapes)
}

fn rudof_with_config(config: RudofConfig, data: &str, shapes: &str) -> Rudof {
    let mut rudof = Rudof::new(config);
    rudof
        .load_data()
        .with_data(&[InputSpec::Str(data.to_owned())])
        .with_data_format(&DataFormat::Turtle)
        .execute()
        .unwrap();
    rudof
        .load_shacl_shapes()
        .with_shacl_schema(&InputSpec::Str(shapes.to_owned()))
        .with_shacl_schema_format(&ShaclFormat::Turtle)
        .execute()
        .unwrap();
    rudof
}

/// The inferred triples, as sorted N-Triples lines
fn inferred(rudof: &Rudof, rule_sets: Option<&[String]>) -> Vec<String> {
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    let mut builder = rudof.infer_shacl(&mut sink);
    if let Some(rule_sets) = rule_sets {
        builder = builder.with_rule_sets(rule_sets);
    }
    let report = builder.execute().unwrap();
    let mut lines: Vec<String> = sink.graph().triples().unwrap().map(|t| t.to_string()).collect();
    assert_eq!(report.triples, lines.len());
    lines.sort();
    lines
}

#[test]
fn infer_shacl_runs_the_rules_of_the_shapes() {
    let rudof = rudof_with(DATA, SHAPES);
    assert_eq!(
        inferred(&rudof, None),
        vec![
            "<http://example.org/r1> <http://example.org/area> \"12\"^^<http://www.w3.org/2001/XMLSchema#integer>",
            "<http://example.org/r2> <http://example.org/area> \"4\"^^<http://www.w3.org/2001/XMLSchema#integer>",
            "<http://example.org/r2> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Square>",
        ]
    );
}

#[test]
fn infer_shacl_runs_a_rule_set() {
    let rudof = rudof_with(DATA, SHAPES);
    let by_iri = inferred(&rudof, Some(&["http://example.org/Squares".to_owned()]));
    assert_eq!(
        by_iri,
        vec!["<http://example.org/r2> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Square>"]
    );
    // A prefixed name uses the prefixes of the shapes graph
    assert_eq!(inferred(&rudof, Some(&[":Squares".to_owned()])), by_iri);
}

#[test]
fn infer_shacl_fails_with_an_unknown_rule_set() {
    let rudof = rudof_with(DATA, SHAPES);
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    let rule_sets = ["http://example.org/Missing".to_owned()];
    let error = rudof
        .infer_shacl(&mut sink)
        .with_rule_sets(&rule_sets)
        .execute()
        .unwrap_err();
    assert!(error.to_string().contains("Missing"), "{error}");
}

#[test]
fn infer_shacl_fails_without_shapes() {
    let rudof = Rudof::new(RudofConfig::default());
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    assert!(rudof.infer_shacl(&mut sink).execute().is_err());
}

#[test]
fn serialize_shacl_inference_writes_turtle() {
    let rudof = rudof_with(DATA, SHAPES);
    let mut out = Vec::new();
    let report = rudof
        .serialize_shacl_inference(&mut out)
        .with_result_format(&ResultDataFormat::NTriples)
        .execute()
        .unwrap();
    let out = String::from_utf8(out).unwrap();
    assert_eq!(report.triples, 3);
    assert_eq!(out.lines().count(), 3, "{out}");
    assert!(out.contains("<http://example.org/Square>"), "{out}");
}

#[test]
fn validation_runs_the_rules_of_sh_entailment_first() {
    let shapes = format!(
        r#"{SHAPES}
    : sh:entailment sh:RulesEntailment .
    :AreaShape a sh:NodeShape ;
      sh:targetClass :Rectangle ;
      sh:property [ sh:path :area ; sh:minCount 1 ] ."#
    );
    let mut rudof = rudof_with(DATA, &shapes);
    rudof.validate_shacl().execute().unwrap();
    assert!(rudof.shacl_validation_results().unwrap().conforms());

    // Without the entailment, the areas are missing
    let mut rudof = rudof_with(DATA, &shapes.replace(": sh:entailment sh:RulesEntailment .", ""));
    rudof.validate_shacl().execute().unwrap();
    assert!(!rudof.shacl_validation_results().unwrap().conforms());
}

/// The check is before the rules, so there are no requests to the service.
#[test]
fn allow_service_applies_to_the_rules() {
    let config = RudofConfig::from_toml_str("[shacl]\nallow_service = false").unwrap();
    let shapes = SHAPES.replace("BIND (", "SERVICE <http://localhost:1/> { ?s ?p ?o } BIND (");
    let shapes = format!("{shapes} : sh:entailment sh:RulesEntailment .");
    let mut rudof = rudof_with_config(config.clone(), DATA, &shapes);
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    let error = rudof.infer_shacl(&mut sink).execute().unwrap_err().to_string();
    assert!(error.contains("allow_service"), "{error}");
    let error = rudof.validate_shacl().execute().unwrap_err().to_string();
    assert!(error.contains("allow_service"), "{error}");

    let rudof = rudof_with_config(config, DATA, SHAPES);
    assert_eq!(inferred(&rudof, None).len(), 3);
}

#[test]
fn rules_do_not_mix_the_blank_nodes_of_the_shapes_and_the_data() {
    let shapes = InputSpec::str(
        "prefix : <http://e.org/> prefix sh: <http://www.w3.org/ns/shacl#>
        :S a sh:NodeShape ; sh:targetNode :a ; sh:rule [
            a sh:TripleRule ; sh:subject :a ; sh:predicate :q ; sh:object :ok ;
            sh:condition [ sh:property [ sh:path :p ; sh:hasValue _:b ] ] ] .
        :a :p _:b .",
    );
    let other = InputSpec::str("prefix : <http://e.org/> :a :p _:b .");
    for (data, expected) in [(other, 0), (shapes.clone(), 1)] {
        let mut rudof = Rudof::new(RudofConfig::default());
        rudof.load_data().with_data(&[data]).execute().unwrap();
        rudof.load_shacl_shapes().with_shacl_schema(&shapes).execute().unwrap();

        let mut sink = GraphSink::new(OxigraphInMemory::new());
        assert_eq!(infer_shacl(&rudof, None, &mut sink).unwrap().triples, expected);
    }
}

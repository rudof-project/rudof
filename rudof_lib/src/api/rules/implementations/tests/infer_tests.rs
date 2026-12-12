use crate::{
    Rudof, RudofConfig,
    formats::{DataFormat, InferenceStrategy, InputSpec, ResultDataFormat, RulesFormat},
    types::{GraphSink, RdfSink},
};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::{NeighsRDF, RDFFormat};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rdf_sink::WriterSink;

const DATA: &str = r"
    PREFIX : <http://example.org/>
    :alice :parent :bob .
    :bob :parent :carol .
";

const RULES: &str = r"
    PREFIX : <http://example.org/>
    RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
    RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
";

fn rudof_with(data: Option<&str>, rules: &str) -> Rudof {
    let mut rudof = Rudof::new(RudofConfig::default());
    if let Some(data) = data {
        rudof
            .load_data()
            .with_data(&[InputSpec::Str(data.to_owned())])
            .with_data_format(&DataFormat::Turtle)
            .execute()
            .unwrap();
    }
    rudof.load_rules(&InputSpec::Str(rules.to_owned())).execute().unwrap();
    rudof
}

fn infer_graph(rudof: &Rudof) -> OxigraphInMemory {
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    let report = rudof.infer(&mut sink).execute().unwrap();
    let graph = sink.graph().clone();
    assert_eq!(report.triples, graph.triples().unwrap().count());
    graph
}

#[test]
fn infer_fails_without_rules() {
    let rudof = Rudof::new(RudofConfig::default());
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    let error = rudof.infer(&mut sink).execute().unwrap_err();
    assert!(error.to_string().contains("No rules loaded"), "{error}");
}

#[test]
fn infer_pushes_the_inferred_triples_into_the_sink() {
    let rudof = rudof_with(Some(DATA), RULES);
    let graph = infer_graph(&rudof);
    assert_eq!(graph.triples().unwrap().count(), 3);
}

#[test]
fn infer_with_the_naive_strategy() {
    let rudof = rudof_with(Some(DATA), RULES);
    let mut sink = GraphSink::new(OxigraphInMemory::new());
    let report = rudof
        .infer(&mut sink)
        .with_strategy(&InferenceStrategy::Naive)
        .execute()
        .unwrap();
    assert_eq!(report.triples, 3);
}

#[test]
fn infer_without_data_uses_an_empty_base_graph() {
    let rules = r"
        PREFIX : <http://example.org/>
        DATA { :alice :parent :bob . }
        RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
    ";
    let rudof = rudof_with(None, rules);
    let graph = infer_graph(&rudof);
    assert_eq!(graph.triples().unwrap().count(), 2);
}

#[test]
fn load_rules_reports_syntax_errors() {
    let mut rudof = Rudof::new(RudofConfig::default());
    let error = rudof
        .load_rules(&InputSpec::Str("RULE { ?x".to_owned()))
        .execute()
        .unwrap_err();
    assert!(error.to_string().contains("Failed to parse"), "{error}");
}

#[test]
fn load_rules_reports_rule_sets_that_are_not_well_formed() {
    let rules = "PREFIX : <http://example.org/> RULE { ?x :p ?y } WHERE { ?x :q ?z }";
    let mut rudof = Rudof::new(RudofConfig::default());
    let error = rudof
        .load_rules(&InputSpec::Str(rules.to_owned()))
        .with_rules_format(&RulesFormat::Srl)
        .execute()
        .unwrap_err();
    assert!(error.to_string().contains("Failed to compile"), "{error}");
}

#[test]
fn load_rules_uses_the_default_prefixes() {
    let mut rudof = Rudof::new(RudofConfig::default());
    let mut prefixes = PrefixMap::new();
    prefixes.add_prefix("ex", IriS::new_unchecked("http://example.org/"));
    rudof.prefixes = Some(prefixes);
    rudof
        .load_rules(&InputSpec::Str("DATA { ex:a ex:p ex:b . }".to_owned()))
        .execute()
        .unwrap();
    assert_eq!(infer_graph(&rudof).triples().unwrap().count(), 1);
}

#[test]
fn load_rules_resolves_relative_iris_against_the_base() {
    let mut rudof = Rudof::new(RudofConfig::default());
    rudof
        .load_rules(&InputSpec::Str("DATA { <a> <p> <b> . }".to_owned()))
        .with_base("http://example.org/")
        .execute()
        .unwrap();
    let mut out = Vec::new();
    let mut sink = WriterSink::new(&mut out);
    rudof.infer(&mut sink).execute().unwrap();
    sink.finish().unwrap();
    assert!(String::from_utf8(out).unwrap().contains("<http://example.org/a>"));
}

#[test]
fn infer_declares_the_prefixes_of_the_rules_on_the_sink() {
    let rudof = rudof_with(Some(DATA), RULES);
    let mut out = Vec::new();
    let mut sink = WriterSink::new(&mut out).with_format(&RDFFormat::Turtle).unwrap();
    rudof.infer(&mut sink).execute().unwrap();
    sink.finish().unwrap();
    let turtle = String::from_utf8(out).unwrap();
    assert!(turtle.contains(":alice :ancestor"), "{turtle}");
}

#[test]
fn reset_rules_forgets_the_rules() {
    let mut rudof = rudof_with(Some(DATA), RULES);
    assert!(rudof.has_rules());
    rudof.reset_rules().execute();
    assert!(!rudof.has_rules());
}

#[test]
fn rules_formats_and_strategies_parse_from_their_names() {
    assert_eq!("srl".parse::<RulesFormat>().unwrap(), RulesFormat::Srl);
    assert_eq!("SPARQL-RL".parse::<RulesFormat>().unwrap(), RulesFormat::Srl);
    assert!("shexc".parse::<RulesFormat>().is_err());
    assert_eq!("naive".parse::<InferenceStrategy>().unwrap(), InferenceStrategy::Naive);
}

#[test]
fn serialize_inference_writes_every_rdf_format() {
    let rudof = rudof_with(Some(DATA), RULES);
    let cases = [
        (
            ResultDataFormat::NTriples,
            "<http://example.org/alice> <http://example.org/ancestor>",
        ),
        (ResultDataFormat::Turtle, ":alice :ancestor"),
        (ResultDataFormat::RdfXml, "rdf:RDF"),
        (ResultDataFormat::JsonLd, "http://example.org/ancestor"),
    ];
    for (format, expected) in cases {
        let mut out = Vec::new();
        let report = rudof
            .serialize_inference(&mut out)
            .with_result_format(&format)
            .with_strategy(&InferenceStrategy::Naive)
            .execute()
            .unwrap();
        assert_eq!(report.triples, 3);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(expected), "{format}: {text}");
    }
}

#[test]
fn serialize_inference_rejects_formats_that_are_not_rdf() {
    let rudof = rudof_with(Some(DATA), RULES);
    let mut out = Vec::new();
    let error = rudof
        .serialize_inference(&mut out)
        .with_result_format(&ResultDataFormat::Svg)
        .execute()
        .unwrap_err();
    assert!(error.to_string().contains("not an RDF format"), "{error}");
}

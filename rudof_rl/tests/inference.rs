//! Inference through the public API, with the two outputs: a `BuildRDF` graph and an `RdfSink`.

#[cfg(test)]
#[cfg(not(target_family = "wasm"))]
mod tests {
    use rudof_rdf::rdf_core::{NeighsRDF, RDFFormat};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use rudof_rdf_sink::{CountingSink, RdfSink};
    use rudof_rl::{InferenceGraph, RuleSetIR, RuleSetParser};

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

    fn infer() -> InferenceGraph {
        let rule_set = RuleSetParser::parse(RULES, None).unwrap();
        let ir = RuleSetIR::compile(&rule_set).unwrap();
        let data = OxigraphInMemory::from_str(DATA, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        ir.infer(&data).unwrap()
    }

    #[test]
    fn infers_the_transitive_closure() {
        assert_eq!(infer().len(), 3);
    }

    #[test]
    fn builds_an_rdf_graph() {
        let graph: OxigraphInMemory = infer().to_graph().unwrap();
        assert_eq!(graph.triples().unwrap().count(), 3);
    }

    #[test]
    fn writes_to_a_sink() {
        let mut sink = CountingSink::new();
        infer().write_to(&mut sink).unwrap();
        assert_eq!(sink.finish().unwrap().triples, 3);
    }
}

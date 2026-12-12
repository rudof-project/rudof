//! Tests of SPARQL 1.2 RL rules and inference. They run natively and on `wasm`.

#[cfg(test)]
mod tests {
    use rudof_wasm::Session;
    #[cfg(target_family = "wasm")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const DATA: &str = r"
prefix : <http://example.org/>
:alice :parent :bob .
:bob :parent :carol .
";

    const RULES: &str = r"
PREFIX : <http://example.org/>
RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
";

    fn session() -> Session {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_rules(RULES, None, None).unwrap();
        rudof
    }

    #[test]
    fn infer_returns_the_inferred_triples() {
        let out = session().infer(Some("ntriples"), None).unwrap();
        assert_eq!(out.lines().count(), 3, "{out}");
        assert!(out.contains("<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> ."));
    }

    #[test]
    fn infer_writes_turtle_by_default() {
        let out = session().infer(None, Some("naive")).unwrap();
        assert!(out.contains(":alice :ancestor"), "{out}");
    }

    #[test]
    fn read_rules_takes_the_format_and_the_base() {
        let mut rudof = Session::new(None);
        rudof
            .read_rules("DATA { <a> <p> <b> . }", Some("srl"), Some("http://example.org/"))
            .unwrap();
        let out = rudof.infer(Some("ntriples"), None).unwrap();
        assert!(out.contains("<http://example.org/a>"), "{out}");
    }

    #[test]
    fn infer_rejects_an_unknown_strategy() {
        assert!(session().infer(None, Some("fast")).is_err());
    }

    #[test]
    fn infer_needs_rules() {
        let mut rudof = session();
        rudof.reset_rules();
        assert!(rudof.infer(None, None).is_err());
    }

    #[test]
    fn read_rules_rejects_bad_rules() {
        let mut rudof = Session::new(None);
        assert!(rudof.read_rules("RULE { ?x", None, None).is_err());
    }
}

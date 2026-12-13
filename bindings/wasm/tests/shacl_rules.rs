//! Tests of SHACL 1.2 inference rules. They run natively and on `wasm`.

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

    const SHAPES: &str = r"
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :parent ;
  sh:rule [ a sh:TripleRule ; sh:predicate :isParent ; sh:object true ] .
:Mothers a sh:RuleSet ; sh:hasRule :MotherRule .
:MotherRule a sh:TripleRule ; sh:subject :carol ; sh:predicate :isMother ; sh:object true .
";

    fn session() -> Session {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shacl(Some(SHAPES), None, None, None).unwrap();
        rudof
    }

    #[test]
    fn infer_shacl_returns_the_inferred_triples() {
        let out = session().infer_shacl(Some("ntriples"), None).unwrap();
        assert_eq!(out.lines().count(), 3, "{out}");
        assert!(
            out.contains("<http://example.org/bob> <http://example.org/isParent>"),
            "{out}"
        );
    }

    #[test]
    fn infer_shacl_runs_a_rule_set() {
        let out = session()
            .infer_shacl(Some("ntriples"), Some(vec![":Mothers".to_string()]))
            .unwrap();
        assert_eq!(out.lines().count(), 1, "{out}");
        assert!(out.contains("isMother"), "{out}");
    }

    #[test]
    fn infer_shacl_needs_shapes() {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        assert!(rudof.infer_shacl(None, None).is_err());
    }
}

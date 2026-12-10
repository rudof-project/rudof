//! A benchmark that measures an error path is worthless, so every case must validate, and its
//! focus nodes must conform.

#![cfg(not(target_family = "wasm"))]

use bench_shex::corpus::{self, Size};
use bench_shex::generate::{self, Generated};
use bench_shex::pipeline;
use rudof_iri::IriS;
use shex_ast::shapemap::ResultShapeMap;
use shex_validation::ValidatorConfig;

fn validate(schema: &str, data: &str, shapemap: &str, base: &IriS, source_iri: &IriS) -> ResultShapeMap {
    let cfg = ValidatorConfig::default();
    let ast = pipeline::parse(schema, Some(base.clone()), source_iri).expect("parse schema");
    let ir = pipeline::compile(&ast, Some(base.clone()), &cfg).expect("compile schema");
    let validator = pipeline::validator_init(&ir, &cfg).expect("create validator");
    let rdf = pipeline::load_rdf(data, base).expect("load data");
    let shapemap = pipeline::parse_shapemap(shapemap, base).expect("parse shapemap");
    pipeline::validate(&validator, &shapemap, &rdf, &ir).expect("validate")
}

fn assert_all_conformant(id: &str, result: &ResultShapeMap) {
    let mut count = 0;
    for (node, label, status) in result.iter() {
        assert!(
            status.is_conformant(),
            "{id}: {node}@{label} is not conformant: {status:?}"
        );
        count += 1;
    }
    assert!(count > 0, "{id}: the shapemap selected no node");
}

fn check_generated(case: Generated) {
    let base = IriS::new_unchecked(Generated::BASE);
    let result = validate(&case.schema, &case.data, &case.shapemap, &base, &base);
    assert_all_conformant(&case.id(), &result);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_corpus_conforms() {
        for case in corpus::load(Size::Small).expect("load small corpus") {
            let result = validate(
                &case.schema_src,
                &case.data_src,
                &case.shapemap_src,
                &case.base,
                &case.source_iri,
            );
            assert_all_conformant(&case.id, &result);
        }
    }

    /// Some FHIR examples do not conform to the FHIR ShEx schema, so this only checks that every
    /// shapemap selects nodes. The FHIR schema takes long to compile, so it is compiled once.
    #[test]
    fn large_corpus_selects_nodes() {
        let cfg = ValidatorConfig::default();
        let cases = corpus::load(Size::Large).expect("load large corpus");
        for schema_case in corpus::distinct_schemas(&cases) {
            let base = &schema_case.base;
            let ast = pipeline::parse(&schema_case.schema_src, Some(base.clone()), &schema_case.source_iri)
                .expect("parse schema");
            let ir = pipeline::compile(&ast, Some(base.clone()), &cfg).expect("compile schema");
            let validator = pipeline::validator_init(&ir, &cfg).expect("create validator");
            for case in cases.iter().filter(|c| c.schema_path == schema_case.schema_path) {
                let rdf = pipeline::load_rdf(&case.data_src, base).expect("load data");
                let shapemap = pipeline::parse_shapemap(&case.shapemap_src, base).expect("parse shapemap");
                let result = pipeline::validate(&validator, &shapemap, &rdf, &ir).expect("validate");
                assert!(result.iter().count() > 0, "{}: the shapemap selected no node", case.id);
                for (node, label, status) in result.iter() {
                    let reason = status.reason();
                    assert!(!reason.contains("not found"), "{}: {node}@{label}: {reason}", case.id);
                }
            }
        }
    }

    #[test]
    fn chain_conforms() {
        for n in [1, 2, 8] {
            check_generated(generate::chain(n));
        }
    }

    #[test]
    fn wide_conforms() {
        let case = generate::wide(5);
        let base = IriS::new_unchecked(Generated::BASE);
        let result = validate(&case.schema, &case.data, &case.shapemap, &base, &base);
        assert_eq!(result.iter().count(), 5, "every person is a focus node");
        assert_all_conformant(&case.id(), &result);
    }

    #[test]
    fn fanout_conforms() {
        check_generated(generate::fanout(1));
        check_generated(generate::fanout(20));
    }

    #[test]
    fn valueset_conforms() {
        check_generated(generate::valueset(1));
        check_generated(generate::valueset(50));
    }

    #[test]
    fn cardinality_conforms() {
        check_generated(generate::cardinality(1));
        check_generated(generate::cardinality(50));
    }
}

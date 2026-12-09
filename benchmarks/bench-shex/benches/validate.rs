use bench_shex::{
    corpus::{self, Size},
    pipeline,
};
use criterion::{BenchmarkId, Criterion};
use shex_validation::ValidatorConfig;

fn bench_validate(c: &mut Criterion) {
    let cases = corpus::load_all().expect("load corpus");
    let cfg = ValidatorConfig::default();

    for size in [Size::Small, Size::Large] {
        let mut group = c.benchmark_group(format!("validate_{}", size.tag()));
        group.sample_size(20);
        for case in cases.iter().filter(|c| c.size == size) {
            // Prepared on the first call only. CodSpeed runs each benchmark in its own process,
            // so a process prepares only the case that it measures.
            let mut prepared = None;
            group.bench_function(BenchmarkId::from_parameter(&case.id), |b| {
                let (validator, shapemap, rdf, schema_ir) = prepared.get_or_insert_with(|| {
                    let ast = pipeline::parse(&case.schema_src, Some(case.base.clone()), &case.source_iri).unwrap();
                    let schema_ir = pipeline::compile(&ast, Some(case.base.clone()), &cfg).unwrap();
                    let validator = pipeline::validator_init(&schema_ir, &cfg).unwrap();
                    let rdf = pipeline::load_rdf(&case.data_src, &case.base).unwrap();
                    let shapemap = pipeline::parse_shapemap(&case.shapemap_src, &case.base).unwrap();
                    (validator, shapemap, rdf, schema_ir)
                });
                b.iter(|| pipeline::validate(validator, shapemap, rdf, schema_ir).unwrap());
            });
        }
        group.finish();
    }
}

criterion::criterion_group!(benches, bench_validate);
criterion::criterion_main!(benches);

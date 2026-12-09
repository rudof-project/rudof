use bench_shex::{
    corpus::{self, Size},
    pipeline,
};
use criterion::{BenchmarkId, Criterion};
use shex_validation::ValidatorConfig;

fn bench_validator_init(c: &mut Criterion) {
    let cases = corpus::load_all().expect("load corpus");
    let cfg = ValidatorConfig::default();

    for size in [Size::Small, Size::Large] {
        let mut group = c.benchmark_group(format!("validator_init_{}", size.tag()));
        if size == Size::Large {
            // Parsing the FHIR schema takes seconds.
            group.sample_size(10);
        }
        for case in corpus::distinct_schemas(&cases).into_iter().filter(|c| c.size == size) {
            // Prepared on the first call only. CodSpeed runs each benchmark in its own process,
            // so a process prepares only the case that it measures.
            let mut schema_ir = None;
            group.bench_function(BenchmarkId::from_parameter(&case.schema_id), |b| {
                let schema_ir = schema_ir.get_or_insert_with(|| {
                    let ast = pipeline::parse(&case.schema_src, Some(case.base.clone()), &case.source_iri).unwrap();
                    pipeline::compile(&ast, Some(case.base.clone()), &cfg).unwrap()
                });
                b.iter(|| pipeline::validator_init(schema_ir, &cfg).unwrap());
            });
        }
        group.finish();
    }
}

criterion::criterion_group!(benches, bench_validator_init);
criterion::criterion_main!(benches);

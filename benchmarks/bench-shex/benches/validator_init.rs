//! `validator_init/<family>/<size>`: IR to `Validator`, with the check for negation cycles.

use bench_shex::{cases, pipeline};
use criterion::{Criterion, criterion_group, criterion_main};
use shex_validation::ValidatorConfig;

fn bench_validator_init(c: &mut Criterion) {
    let base = pipeline::base();
    let cfg = ValidatorConfig::default();
    let mut group = c.benchmark_group("validator_init");
    for case in cases::schema_cases() {
        // CodSpeed runs each benchmark in its own process, so the input is built on the first
        // call, for the benchmark that runs.
        let mut ir = None;
        group.bench_function(&case.id, |b| {
            let ir = ir.get_or_insert_with(|| {
                let ast = pipeline::parse(&case.schema, Some(base.clone()), &base).unwrap();
                pipeline::compile(&ast, Some(base.clone()), &cfg).unwrap()
            });
            b.iter(|| pipeline::validator_init(ir, &cfg).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, bench_validator_init);
criterion_main!(benches);

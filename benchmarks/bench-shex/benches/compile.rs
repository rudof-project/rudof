//! `compile/<family>/<size>`: AST to IR.

use bench_shex::{cases, pipeline};
use criterion::{Criterion, criterion_group, criterion_main};
use shex_validation::ValidatorConfig;

fn bench_compile(c: &mut Criterion) {
    let base = pipeline::base();
    let cfg = ValidatorConfig::default();
    let mut group = c.benchmark_group("compile");
    for case in cases::schema_cases() {
        // CodSpeed runs each benchmark in its own process, so the input is built on the first
        // call, for the benchmark that runs.
        let mut ast = None;
        group.bench_function(&case.id, |b| {
            let ast = ast.get_or_insert_with(|| pipeline::parse(&case.schema, Some(base.clone()), &base).unwrap());
            b.iter(|| pipeline::compile(ast, Some(base.clone()), &cfg).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, bench_compile);
criterion_main!(benches);

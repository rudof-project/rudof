//! `parse/<family>/<size>`: ShExC text to AST.

use bench_shex::{cases, pipeline};
use criterion::{Criterion, criterion_group, criterion_main};

fn bench_parse(c: &mut Criterion) {
    let base = pipeline::base();
    let mut group = c.benchmark_group("parse");
    for case in cases::schema_cases() {
        group.bench_function(&case.id, |b| {
            b.iter(|| pipeline::parse(&case.schema, Some(base.clone()), &base).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, bench_parse);
criterion_main!(benches);

//! `validate/<family>/<variant>`: validation of the shapemap, with the schema compiled and the
//! data loaded.

use bench_shex::{cases, pipeline::Prepared};
use criterion::{Criterion, criterion_group, criterion_main};

fn bench_validate(c: &mut Criterion) {
    let mut group = c.benchmark_group("validate");
    for case in cases::validate_cases() {
        // CodSpeed runs each benchmark in its own process, so the input is built on the first
        // call, for the benchmark that runs.
        let mut prepared = None;
        group.bench_function(&case.id, |b| {
            let prepared = prepared.get_or_insert_with(|| Prepared::new(&case.inputs).unwrap());
            b.iter(|| prepared.validate().unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, bench_validate);
criterion_main!(benches);

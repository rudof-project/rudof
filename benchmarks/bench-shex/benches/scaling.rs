use bench_shex::generate::{self, Generated};
use bench_shex::pipeline;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use rudof_iri::IriS;
use shex_validation::ValidatorConfig;

type Generator = fn(usize) -> Generated;

/// How validation time grows with the size of each generated case.
const VALIDATE: &[(Generator, &[usize])] = &[
    (generate::chain, &[4, 16, 64, 256, 1024]),
    (generate::wide, &[10, 100, 1_000, 10_000]),
    (generate::fanout, &[10, 100, 1_000]),
    (generate::valueset, &[10, 100, 1_000, 10_000]),
    (generate::cardinality, &[10, 100, 1_000]),
];

/// How schema loading grows, for the generators whose schema grows.
const SCHEMA: &[(Generator, &[usize])] = &[
    (generate::chain, &[4, 16, 64, 256, 1024]),
    (generate::fanout, &[10, 100, 1_000]),
    (generate::valueset, &[10, 100, 1_000, 10_000]),
];

fn bench_validate(c: &mut Criterion) {
    let cfg = ValidatorConfig::default();
    let base = IriS::new_unchecked(Generated::BASE);
    let mut group = c.benchmark_group("scaling_validate");
    group.sample_size(20);
    for (generator, sizes) in VALIDATE {
        for &n in *sizes {
            let case = generator(n);
            let ast = pipeline::parse(&case.schema, Some(base.clone()), &base).unwrap();
            let ir = pipeline::compile(&ast, Some(base.clone()), &cfg).unwrap();
            let validator = pipeline::validator_init(&ir, &cfg).unwrap();
            let rdf = pipeline::load_rdf(&case.data, &base).unwrap();
            let shapemap = pipeline::parse_shapemap(&case.shapemap, &base).unwrap();
            group.bench_function(BenchmarkId::new(case.family, n), |b| {
                b.iter(|| pipeline::validate(&validator, &shapemap, &rdf, &ir).unwrap());
            });
        }
    }
    group.finish();
}

fn bench_schema(c: &mut Criterion) {
    let cfg = ValidatorConfig::default();
    let base = IriS::new_unchecked(Generated::BASE);
    let mut group = c.benchmark_group("scaling_schema");
    group.sample_size(20);
    for (generator, sizes) in SCHEMA {
        for &n in *sizes {
            let case = generator(n);
            group.bench_function(BenchmarkId::new(case.family, n), |b| {
                b.iter(|| {
                    let ast = pipeline::parse(&case.schema, Some(base.clone()), &base).unwrap();
                    let ir = pipeline::compile(&ast, Some(base.clone()), &cfg).unwrap();
                    pipeline::validator_init(&ir, &cfg).unwrap()
                });
            });
        }
    }
    group.finish();
}

criterion_group!(benches, bench_validate, bench_schema);
criterion_main!(benches);

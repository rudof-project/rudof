# bench-shex

Criterion benchmarks for the ShEx pipeline of rudof. They measure each stage on its own, on a fixed corpus and on generated cases whose size is a parameter.

## Corpus

The cases are in `corpus/small.zip` and `corpus/large.zip`. Each zip has a `manifest.toml` and the case files. On first use, the benchmarks extract the zips to `target/bench-shex/corpus/`. If `CARGO_TARGET_DIR` is set, they use `bench-shex/corpus/` in that folder. A hash of the zip is stored with the extraction, so a changed zip replaces the old copy.

- `small`: 15 cases from [shexTest](https://github.com/shexSpec/shexTest), one for each ShEx feature. Times are in microseconds.
- `large`: the FHIR R5 schema, as one file and split with `IMPORT`, with 9 FHIR examples. Times are in milliseconds, and seconds for the schema stages.

The `README.md` in each zip lists the cases and their origin.

## Generated cases

`src/generate.rs` builds cases of any size, without files:

| Generator | What grows |
| --- | --- |
| `chain(n)` | A chain of `n` shapes, each one a reference to the next, as in issue [#730](https://github.com/rudof-project/rudof/issues/730). |
| `wide(n)` | The number of focus nodes for one shape. |
| `fanout(n)` | The number of triple constraints in one shape. |
| `valueset(n)` | The number of values in a value set. |
| `cardinality(n)` | The upper bound `{0,n}` of one triple constraint, and the values that match it. |

## Benchmarks

| Bench | What it measures |
| --- | --- |
| `parse` | ShExC text to AST, once for each distinct schema |
| `compile` | AST to IR, once for each distinct schema |
| `validator_init` | IR to `Validator` (it detects negation cycles), once for each distinct schema |
| `validate` | Validation of the shapemap of each case |
| `scaling` | `scaling_validate`: validation of each generated case. `scaling_schema`: parse, compile and validator start of the generators whose schema grows |
| `end_to_end` | The `rudof_lib` flow: load the files, validate and serialize the result |
| `validate_precompiled` | The same flow from ShExC (`from_source`) and from a `.rsir` cache (`from_precompiled`) |

`end_to_end` and `validate_precompiled` read files, so they vary more than the others. `validate_precompiled` writes its `.rsir` files to `target/bench-shex/precompiled/` on every run.

The corpus benchmarks have two groups each, `<stage>_small` and `<stage>_large`, so that the plots of a group have a comparable scale.

## Running

All benchmarks:

```sh
cargo bench -p bench-shex
```

One benchmark:

```sh
cargo bench -p bench-shex --bench scaling
```

A subset, by group or case:

```sh
cargo bench -p bench-shex --bench compile -- compile_small
cargo bench -p bench-shex --bench scaling -- scaling_validate/chain
```

Each benchmark once, to make sure that all of them run:

```sh
cargo bench -p bench-shex -- --test
```

Criterion writes HTML reports to `target/criterion/`. Open `target/criterion/report/index.html` for the overview.

## CI

The `CodSpeed` workflow runs these benchmarks with [CodSpeed](https://codspeed.io) on every push to `master` and on every pull request. The `criterion` dev-dependency is `codspeed-criterion-compat`. Outside CodSpeed, it runs as plain Criterion.

CI uses simulation mode. CodSpeed runs each benchmark under Valgrind and counts CPU instructions, so the results do not depend on the load of the runner. Simulation does not measure the time of I/O, so `end_to_end` and `validate_precompiled` show only their CPU work.

Valgrind is many times slower than native, so CodSpeed runs a smaller suite:

- `scaling` skips the sizes over 1000: `chain/1024`, `wide/10000` and `valueset/10000`.
- `end_to_end` and `validate_precompiled` skip the large corpus. Each of their runs parses the FHIR schema again, and `parse`, `compile` and `validate` already measure it.

`cargo codspeed build` sets `--cfg codspeed`, and `bench_shex::CODSPEED` reads it.

CodSpeed runs each benchmark in its own process. Each benchmark prepares its inputs on its first call, so a process prepares only the case that it measures.

To build the benchmarks as CI does, install `cargo-codspeed` and build:

```sh
cargo install cargo-codspeed --locked
cargo codspeed build -p bench-shex
cargo codspeed run -p bench-shex
```

Outside the CodSpeed action, `cargo codspeed run` runs each benchmark once and makes no measurement. It prints `Checked:` for each benchmark that ran.

## Tests

`cargo test -p bench-shex` runs every case once. If a stage returns an error, the test fails. The focus nodes of the small corpus and of the generated cases must conform. The FHIR shapemaps must select nodes. Some FHIR examples do not conform to the FHIR ShEx schema, so the test does not require it.

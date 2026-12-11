# bench-shex

Criterion microbenchmarks for the ShEx engine of rudof. They detect performance regressions on pull requests. Each benchmark measures one stage on one mechanism, so its name tells you where to look when it gets slower.

## Cases

`src/cases.rs` generates every case in Rust, with the fixed base `http://example.org/`. The suite reads no files, so the instruction count does not depend on the machine.

Each validation family has a conformant case and a non-conformant case. A non-conformant node is often the expensive path, because the engine tries every alternative before it rejects the node. The suite does not measure error paths, such as a schema that does not parse.

A family whose cost grows with a parameter runs at two sizes, `n` and `4n`. Two points show if a change makes linear work quadratic.

| Family | Mechanism | `n` |
| --- | --- | --- |
| `datatype` | Datatypes with numeric and length facets | |
| `pattern` | A regular expression on strings | |
| `valueset` | A value set of `n` IRIs | 64 |
| `nodekind` | `IRI`, `LITERAL`, `BNODE` and `NONLITERAL` | |
| `eachof` | An `EachOf` of `n` triple constraints | 16 |
| `oneof` | A `OneOf` of 8 alternatives | |
| `cardinality` | One triple constraint with cardinality `{n}` | 32 |
| `extra` | `EXTRA` on a predicate that two triple constraints repeat | |
| `closed` | A `CLOSED` shape | |
| `chain` | A chain of `n` references, as in issue [#730](https://github.com/rudof-project/rudof/issues/730) | 4 |
| `mutual` | Two shapes that refer to each other, on a ring of nodes | |
| `not` | `NOT` on a referenced shape | |
| `and` | An `AND` of 8 shapes | |
| `or` | An `OR` of 8 shapes | |
| `extends` | A hierarchy of `n` shapes, each one `EXTENDS` the one before | 4 |
| `focus` | `n` focus nodes, selected with `{FOCUS a ex:Person}` | 16 |

The comment of each generator says what makes its non-conformant case fail.

## Benchmarks

The names follow `<stage>/<family>/<variant>`. CodSpeed keeps the history of a benchmark by its name, so do not rename a family or a variant without a reason. The variants carry `n` and `4n`, not the number, so the history survives a change of `n`.

| Bench | What it measures | Names |
| --- | --- | --- |
| `parse` | ShExC text to AST | `parse/<family>/n`, `parse/<family>/4n` |
| `compile` | AST to IR | `compile/<family>/n`, `compile/<family>/4n` |
| `validator_init` | IR to `Validator`, with the check for negation cycles | `validator_init/<family>/n`, `validator_init/<family>/4n` |
| `validate` | Validation of the shapemap, with the schema compiled and the data loaded | `validate/<family>/conformant`, `validate/<family>/nonconformant_4n` |

The schema stages run on the schemas of `valueset`, `eachof`, `chain` and `extends`. The `validate` stage runs on every family.

Natively, most benchmarks take less than 3 ms for each iteration. The `parse` benchmarks take between 5 and 85 ms, because the ShExC parser has a high cost for each byte of input. CodSpeed runs each benchmark under Valgrind, which is much slower than native code. If you add a case, keep it small.

Each benchmark prepares its inputs on its first call. CodSpeed runs each benchmark in its own process, so a process prepares only the case that it measures.

## Running

All benchmarks:

```sh
cargo bench -p bench-shex
```

One stage:

```sh
cargo bench -p bench-shex --bench validate
```

A subset, by name:

```sh
cargo bench -p bench-shex --bench validate -- validate/oneof
```

Each benchmark once, to make sure that all of them run:

```sh
cargo bench -p bench-shex --bench '*' -- --test
```

Criterion writes HTML reports to `target/criterion/`. Open `target/criterion/report/index.html` for the overview.

## CI

The `CodSpeed` workflow runs these benchmarks with [CodSpeed](https://codspeed.io) on every push to `master` and on every pull request. The `criterion` dev-dependency is `codspeed-criterion-compat`. Outside CodSpeed, it runs as plain Criterion.

CI uses simulation mode. CodSpeed runs each benchmark under Valgrind and counts CPU instructions, so the results do not depend on the load of the runner.

To build the benchmarks as CI does, install `cargo-codspeed` and build:

```sh
cargo install cargo-codspeed --locked
cargo codspeed build -p bench-shex
cargo codspeed run -p bench-shex
```

Outside the CodSpeed action, `cargo codspeed run` runs each benchmark once and makes no measurement. It prints `Checked:` for each benchmark that ran.

## Tests

`cargo test -p bench-shex` runs every case once. Each case declares its expected result, and the test makes sure that every focus node has it. A change that breaks validation then fails the test, and it does not look like a speedup in the benchmarks.

The test also makes sure that each non-conformant case differs from its conformant pair only in the data. The non-conformant result then comes from the data, not from a shape label that the schema does not have.

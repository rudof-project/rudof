# Testing

This page describes how to run the tests of rudof from its source code. It also describes how to run the test suites of SHACL, ShEx and SPARQL-RL.

## Before you start

You need [Rust](https://www.rust-lang.org/tools/install) and the source code of rudof. The test suites are git submodules. This command downloads the source code and the test suites:

```sh
git clone --recurse-submodules https://github.com/rudof-project/rudof
cd rudof
```

If you already have the source code, download only the test suites:

```sh
git submodule update --init --recursive
```

Some tests draw diagrams, so they need [Graphviz](https://graphviz.org/download/).

Run all the commands of this page in the root folder of the repository.

## How to test

| Command | What it runs |
| --- | --- |
| `cargo test --workspace` | All the tests. It needs Python 3.10 or later. |
| `cargo test --workspace --exclude pyrudof` | All the tests, without the Python bindings. |
| `cargo test -p shacl` | The tests of one crate. |
| `cargo test -p shacl --lib` | The unit tests of one crate. |
| `cargo test -p shacl --test shacl_testsuite` | One file of integration tests. |
| `cargo test -p shacl ui::` | The tests with `ui::` in their name. |

By default, `cargo test` stops after the first crate with a failed test. To run all the tests, add `--no-fail-fast`:

```sh
cargo test --workspace --no-fail-fast
```

To see the text that the tests print, add `-- --nocapture`:

```sh
cargo test -p shacl ui:: -- --nocapture
```

The Python package has its own tests. See the [README of the Python bindings](https://github.com/rudof-project/rudof/tree/master/bindings/python#testing).

If a test cannot find the Python library `libpython3`, see the [contributing guide](https://github.com/rudof-project/rudof/blob/master/CONTRIBUTING.md#run-the-tests).

## SHACL test-suite

The program `shacl_testsuite` runs the [W3C test suite of SHACL 1.2](https://github.com/w3c/data-shapes). Without options, it shows a table with the results of each conformance criterion:

```sh
cargo run -p shacl_testsuite
```

```text
Criterion              Tests  Passed  Failed  Untested
Core                     174     174       0         0  100%
InferenceRules            48      48       0         0  100%
NodeExpr                 284     284       0         0  100%
SPARQLValidation          89      89       0         0  100%
SPARQLNodeExpr             5       5       0         0  100%
SPARQLCustomFunctions      5       5       0         0  100%
Unspecified                4       4       0         0  100%
Passed: 609, Failed: 0, Untested: 0, Total: 609
```

`Untested` is for the tests that the program cannot run. `Unspecified` has the tests without a criterion.

### Select the tests

Use `-e` for a test or a folder, and `-t` for a conformance criterion. You can repeat these options.

```sh
cargo run -p shacl_testsuite -- -e core/node -p basic
```

```text
Passed: 55, Failed: 0, Untested: 0, Total: 55
```

```sh
cargo run -p shacl_testsuite -- -t Core
```

```text
Criterion  Tests  Passed  Failed  Untested
Core         174     174       0         0  100%
Passed: 174, Failed: 0, Untested: 0, Total: 174
```

### Select the output

Use `-p` to select what to show:

| Option | Output |
| --- | --- |
| `-p basic` | The number of tests with each result, in one line. |
| `-p summary` | The results of each conformance criterion (default). |
| `-p failed-simple` | The names of the failed tests. |
| `-p failed` | The failed tests, with a short reason. |
| `-p detail` | All the information of the failed tests, or of the tests that `-e` selects. |
| `-p passed` | The names of the passed tests. |
| `-p untested` | The tests that did not run, with the reason. |
| `-p all` | The result of every test. |
| `-p earl` | The EARL report, in Turtle. |
| `-p earl-failed` | The EARL report with only the failed tests. |

To write the output to a file, add `-o`. For example, this command writes the [implementation report](https://w3c.github.io/data-shapes/shacl12-test-suite/reports.html) for the W3C:

```sh
cargo run -p shacl_testsuite -- -p earl -o rudof-shacl12-earl.ttl
```

### Select the engine

rudof has two engines for SHACL. By default, the program uses the `native` engine. Use `--engine sparql` for the engine that uses SPARQL queries. With `--engine both`, a test passes only if it passes with the two engines:

```sh
cargo run -p shacl_testsuite -- --engine both
```

### Run other test suites

Use `-s` for the folder of a different test suite. For example, this command runs the test suite of SHACL 1.0:

```sh
cargo run -p shacl_testsuite -- -s shacl/tests/data-shapes/data-shapes-test-suite
```

```text
Criterion    Tests  Passed  Failed  Untested
Core            98      98       0         0  100%
Unspecified     22      18       4         0   81%
Passed: 116, Failed: 4, Untested: 0, Total: 120
```

The 4 failed tests are known. SHACL 1.2 changed or removed the behavior that they expect.

The [README of `shacl_testsuite`](https://github.com/rudof-project/rudof/tree/master/shacl_testsuite) has the other options and the steps to send the report to the W3C.

## ShEx test-suite

The program `shex_testsuite` runs the [ShEx test suite](https://github.com/shexSpec/shexTest). Without options, it runs the validation tests and shows the totals in the last line:

```sh
cargo run -p shex_testsuite
```

```text
Passed: 1195, Failed: 0, Skipped: 0, Not implemented: 0
```

Some tests also print text before the last line, because they run semantic actions.

### Select the type of test

The test suite has four types of tests. Each type has a manifest (`-m`) and a mode (`-f`):

| Tests | What they check | Passed | Failed | Options |
| --- | --- | --- | --- | --- |
| Validation | The result of the validation of data with a schema. | 1195 | 0 | None. This is the default. |
| Schemas | rudof reads the correct schemas. | 441 | 3 | `-m shex_testsuite/shexTest/schemas/manifest.jsonld -f schemas` |
| Negative syntax | rudof rejects the schemas with a syntax error. | 105 | 0 | `-m shex_testsuite/shexTest/negativeSyntax/manifest.jsonld -f negative-syntax` |
| Negative structure | rudof rejects the schemas with an incorrect structure. | 17 | 2 | `-m shex_testsuite/shexTest/negativeStructure/manifest.jsonld -f negative-structure` |

For example, run the negative syntax tests:

```sh
cargo run -p shex_testsuite -- -m shex_testsuite/shexTest/negativeSyntax/manifest.jsonld -f negative-syntax
```

```text
Passed: 105, Failed: 0, Skipped: 0, Not implemented: 0
```

### Select the tests

Use `-e` for the name of a test, and `-t` for a trait. The other tests are skipped:

```sh
cargo run -p shex_testsuite -- -e nPlus1
```

```text
Passed: 1, Failed: 0, Skipped: 1194, Not implemented: 0
```

```sh
cargo run -p shex_testsuite -- -t TriplePattern
```

```text
Passed: 45, Failed: 0, Skipped: 1150, Not implemented: 0
```

### Select the output

Use `-p` to select what to show:

| Option | Output |
| --- | --- |
| `-p basic` | The number of tests with each result, in one line (default). |
| `-p failed-simple` | The names of the failed tests. |
| `-p failed` | The failed tests, with the reason. |
| `-p passed` | The names of the passed tests. |
| `-p not-implemented` | The tests that rudof does not implement. |
| `-p all` | The result of every test. |

### Select the syntax of the schemas

By default, the program reads the schemas in the compact syntax (ShExC). Use `-s shexj` for the JSON syntax (ShExJ):

```sh
cargo run -p shex_testsuite -- -s shexj
```

With this option, 11 validation tests fail now, because rudof cannot read their JSON schemas.

### Run the tests for RDF 1.2

rudof has its own tests for the [RDF 1.2 features of ShEx](../guides/shex-rdf12.md). Run them with this command:

```sh
cargo test -p shex_testsuite --test rdf12_suite
```

The [README of `shex_testsuite`](https://github.com/rudof-project/rudof/tree/master/shex_testsuite) has all the options.

## SPARQL-RL test-suite

The program `srl_testsuite` runs the [W3C test suite of SPARQL 1.2 RL](https://github.com/w3c/data-shapes/tree/gh-pages/shacl12-test-suite/tests/sparql-rl), the SPARQL rule language. Without options, it shows a table with the results of each directory:

```sh
cargo run -p srl_testsuite
```

```text
Directory       Tests  Passed  Failed  Untested
syntax            212     212       0         0  100%
wellformed         86      86       0         0  100%
stratification     21      21       0         0  100%
eval               66      66       0         0  100%
eval2               4       4       0         0  100%
examples            5       5       0         0  100%
Passed: 394, Failed: 0, Untested: 0, Total: 394
```

Use `-e` for a test or a folder. You can repeat this option:

```sh
cargo run -p srl_testsuite -- -e wellformed -p basic
```

```text
Passed: 86, Failed: 0, Untested: 0, Total: 86
```

The option `-p` has the same values as in the program `shacl_testsuite`. For example, this command writes the [implementation report](https://w3c.github.io/data-shapes/shacl12-test-suite/reports-srl.html) for the W3C:

```sh
cargo run -p srl_testsuite -- -p earl -o rudof-sparql-rl-earl.ttl
```

The [README of `srl_testsuite`](https://github.com/rudof-project/rudof/tree/master/srl_testsuite) has the other options and the steps to send the report to the W3C.

## Regression tests

The three programs show the results, but they do not stop with an error if a test fails. The next commands compare the results with the known failures, and they fail if there is a difference. `cargo test --workspace` also runs them.

```sh
cargo test -p shacl --test shacl_testsuite
cargo test -p shex_testsuite
cargo test -p rudof_rl --test sparql_rl_testsuite
```

## See also

- [ShEx for RDF 1.2](../guides/shex-rdf12.md)
- [SHACL 1.2 Core](../guides/shacl12-core.md)
- [rudof shacl-validate](../cli_usage/shacl_validate.md)
- [rudof shex-validate](../cli_usage/shex_validate.md)

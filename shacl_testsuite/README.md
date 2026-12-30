# shacl_testsuite

A command line runner for the [W3C SHACL test suites](https://github.com/w3c/data-shapes). It shows the results of rudof, and it writes the [implementation report](https://w3c.github.io/data-shapes/shacl12-test-suite/reports.html) for the W3C in [EARL](https://www.w3.org/TR/EARL10-Schema/).

This crate is part of [rudof](https://github.com/rudof-project/rudof). It is not published to crates.io.

## Setup

The test suites are git submodules in `shacl/tests/data-shapes/`. Run this command in the repository root:

```sh
git submodule update --init --recursive
```

## Usage

Run the commands in the repository root. Without options, the runner executes the SHACL 1.2 test suite and shows a summary:

```sh
cargo run -p shacl_testsuite
```

```
Criterion              Tests  Passed  Failed  Untested
Core                     174     128      46         0   73%
InferenceRules            48      45       3         0   93%
NodeExpr                 284     233      51         0   82%
SPARQLValidation          89      65      24         0   73%
SPARQLNodeExpr             5       4       1         0   80%
SPARQLCustomFunctions      5       0       5         0    0%
Unspecified                4       0       0         4    0%
Passed: 475, Failed: 130, Untested: 4, Total: 609
```

The table has the conformance criteria of the W3C page. A test can have several criteria. `Untested` is for the tests that the runner cannot execute, such as the tests of SHACL UI. The W3C page counts all the tests of the suite, also the tests that are not approved.

### See the failed tests

`-p failed-simple` shows only the names. `-p failed` also shows a short reason:

```sh
cargo run -p shacl_testsuite -- -t SPARQLNodeExpr -p failed
```

```
--- Failed ---
sparql/targets/targetNode-select-001: native engine: expected a report, got a failure: Validation error: A sh:targetNode node expression has no focus node to read, but Select( PREFIX ex: <http://example.com/ns#> PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#> SELECT ?person WHERE { ?person a/rdfs:subClassOf* ex:Person . ?person ex:age ?age . FILTER (?age < 18) . } ) reads one
Passed: 4, Failed: 1, Untested: 0, Total: 5
```

### See one test

`-p detail` shows the complete difference between the expected and the actual result, and then the test file. Use `-e` to select the test:

```sh
cargo run -p shacl_testsuite -- -e core/node/closed-003 -p detail
```

```
=== core/node/closed-003 ===
Label:    Test of sh:closed at node shape 003
Type:     sht:Validate
Criteria: Core
Status:   approved
File:     /home/alice/rudof/shacl/tests/data-shapes/shacl12-test-suite/tests/core/node/closed-003.ttl
Result:   failed

native engine: 1 missing result, 0 unexpected results, sh:conforms is true
Missing results:
- focus node: http://example.com/ns#InvalidInstance1
  component: http://www.w3.org/ns/shacl#ClosedConstraintComponent
  path: http://example.com/ns#subClassProperty1
  value: "1"^^xsd:integer
  severity: http://www.w3.org/ns/shacl#Violation
  source shape: http://example.com/ns#RootClass

--- Test file ---
@prefix dash: <http://datashapes.org/dash#> .
@prefix ex: <http://example.com/ns#> .
@prefix mf: <http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#> .
...
```

`-e` accepts:

- the name of a test, such as `core/node/closed-003`
- the last part of the name, such as `closed-003`
- the IRI of a test, such as `urn:x-shacl-test:/core/node/closed-003`
- a folder, such as `core/node`

### Write the report for the W3C

1. Update the test suite to its latest version:

   ```sh
   git submodule update --remote shacl/tests/data-shapes
   ```

2. Write the report:

   ```sh
   cargo run -p shacl_testsuite -- -p earl -o rudof-shacl12-earl.ttl
   ```

3. Copy the file to the folder `shacl12-test-suite/reports/` of your fork of [w3c/data-shapes](https://github.com/w3c/data-shapes). The base branch is `gh-pages`.
4. To see the page on your computer, run `python3 -m http.server` in the folder `shacl12-test-suite` and open <http://localhost:8000/reports.html>.
5. Open a pull request in w3c/data-shapes.
6. Restore the version of the test suite that rudof uses in its tests:

   ```sh
   git submodule update shacl/tests/data-shapes
   ```

The report has the version and the commit of rudof, and the commit of the test suite. If the sources of rudof have changes that are not in a commit, the name of rudof ends with `-dirty`. Commit your changes before you write the report.

`-p earl-failed` writes a smaller report that has only the failed tests. Do not send this report to the W3C. The page shows "no data" for the tests that are not in a report.

The SPARQL-RL tests are a different test suite, with its own page. This runner does not execute them. See [`rudof_rl`](../rudof_rl).

### Options

| Option | Description |
| --- | --- |
| `-s`, `--suite <FOLDER>` | The root folder of the test suite. It has the file `tests/manifest.ttl`. |
| `-c`, `--config <FILE>` | The configuration file. The default is [`shacl_testsuite/config.toml`](./config.toml). |
| `-p`, `--print-result-mode <MODE>` | What to show. The next table has the modes. |
| `-e`, `--entry <NAME>` | Run only this test or folder. You can repeat it. |
| `-t`, `--criterion <NAME>` | Run only the tests of this conformance criterion. You can repeat it. |
| `-x`, `--run-mode <MODE>` | `collect-errors` runs all the tests (default). `fail-first-error` stops after the first failed test. |
| `--engine <ENGINE>` | The engine that validates the data: `native` (default), `sparql` or `both`. With `both`, a test passes only if it passes with the two engines. |
| `-o`, `--output-file <FILE>` | Write the output to a file. |

| Mode | Output |
| --- | --- |
| `basic` | The number of tests with each result, in one line. |
| `summary` | The results of each conformance criterion (default). |
| `failed-simple` | The names of the failed tests. |
| `failed` | The failed tests, with a short reason. |
| `detail` | All the information of the failed tests, or of the tests that `-e` selects. |
| `passed` | The names of the passed tests. |
| `untested` | The tests that did not run, with the reason. |
| `all` | The result of every test. |
| `earl` | The EARL report, in Turtle. |
| `earl-failed` | The EARL report with only the failed tests. |

The configuration file has the default values of `suite` and `engine`. It also has two lists:

- `excluded_entries` has the tests that the runner does not execute. They are untested in the results.
- `single_entries` has the only tests that the runner executes. `-e` replaces this list.

### Other test suites

The runner also executes the test suite of SHACL 1.0 and the [rudof test suite](../shacl/tests/rudof-test-suite):

```sh
cargo run -p shacl_testsuite -- -s shacl/tests/data-shapes/data-shapes-test-suite
cargo run -p shacl_testsuite -- -s shacl/tests/rudof-test-suite
```

## Regression tests

The runner does not fail if a test of the suite fails. The regression test is in the `shacl` crate. It compares the results with the known failures in [`shacl/tests/ignored.toml`](../shacl/tests/ignored.toml):

```sh
cargo test -p shacl --test shacl_testsuite
```

## Internals

| Module | Purpose |
| --- | --- |
| `manifest` | `ManifestWalker` reads the manifests and gives the tests, with their type and their conformance criteria. |
| `runner` | `run_entry` runs one test and gives a `TestOutcome`. There is one module for each type of test. |
| `suite` | `TestSuite` selects and runs the tests of a suite. |
| `run_result` | `SuiteRunResult` has the results of a run. |
| `print_result_mode` | Shows the results as text. |
| `earl` | Writes the results as an EARL report, with [`rudof_earl`](https://crates.io/crates/rudof_earl). |
| `config`, `run_mode` | The configuration file and the options of the command line. |

The tests of the crate use the small suite in `tests/fixtures/suite`:

```sh
cargo test -p shacl_testsuite
```

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

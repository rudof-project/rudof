# srl_testsuite

A command line runner for the [W3C test suite of SPARQL 1.2 RL](https://github.com/w3c/data-shapes/tree/gh-pages/shacl12-test-suite/tests/sparql-rl), the SPARQL rule language. It shows the results of [`rudof_rl`](../rudof_rl), and it writes the [implementation report](https://w3c.github.io/data-shapes/shacl12-test-suite/reports-srl.html) for the W3C in [EARL](https://www.w3.org/TR/EARL10-Schema/).

This crate is part of [rudof](https://github.com/rudof-project/rudof). It is not published to crates.io.

## Setup

The test suite is a git submodule in `rudof_rl/tests/data-shapes`. Run this command in the repository root:

```sh
git submodule update --init --recursive
```

## Usage

Run the commands in the repository root. Without options, the runner executes all the tests and shows a summary:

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

The table has the directories of the W3C page. `Untested` is for the tests that the runner cannot execute.

### See the failed tests

`-p failed-simple` shows only the names. `-p failed` also shows a short reason. The W3C test suite has no failed tests now, so this example uses the small test suite in the tests of this crate:

```sh
cargo run -p srl_testsuite -- -s srl_testsuite/tests/fixtures/suite -p failed
```

```text
--- Failed ---
syntax/test_3 (bad.srl as a positive test): rejected: Parse error on line 1, column 7: Expected '}' at ?x Context: Parse error on line 1, column 8: Syntax error: Tag at ?x
syntax/test_10 (good.srl as a negative test): accepted a rule set with a syntax error
eval/fail: the inference graph is not the expected one
Passed: 7, Failed: 3, Untested: 1, Total: 11
```

### See one test

`-p detail` shows the complete difference between the expected and the actual result, and then the rules. Use `-e` to select the test:

```sh
cargo run -p srl_testsuite -- -s srl_testsuite/tests/fixtures/suite -e eval/fail -p detail
```

```text
=== eval/fail ===
Name:     fail
Type:     srlt:RulesEvalTest
Rules:    /home/alice/rudof/srl_testsuite/tests/fixtures/suite/eval/ancestors.srl
Data:     /home/alice/rudof/srl_testsuite/tests/fixtures/suite/eval/data.ttl
Result:   failed

the inference graph is not the expected one
--- Expected ---
<http://example.org/alice> <http://example.org/parent> <http://example.org/bob> .
<http://example.org/bob> <http://example.org/parent> <http://example.org/carol> .
--- Actual ---
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/bob> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> .
<http://example.org/bob> <http://example.org/ancestor> <http://example.org/carol> .

--- Rules ---
PREFIX : <http://example.org/>
RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }

Passed: 0, Failed: 1, Untested: 0, Total: 1
```

`-e` accepts:

- the name of a test, such as `eval/eval-basic-01`
- the last part of the name, such as `eval-basic-01`
- the name of the test in the manifest, such as `syntax-ruleset-structure-01.srl`
- the IRI of a test, such as `https://w3c.github.io/rdf-tests/sparql-rl/syntax/test_1`
- a folder, such as `eval`

### Write the report for the W3C

1. Update the test suite to its latest version:

   ```sh
   git submodule update --remote rudof_rl/tests/data-shapes
   ```

2. Write the report:

   ```sh
   cargo run -p srl_testsuite -- -p earl -o rudof-sparql-rl-earl.ttl
   ```

3. Copy the file to the folder `shacl12-test-suite/reports/sparql-rl/` of your fork of [w3c/data-shapes](https://github.com/w3c/data-shapes). The base branch is `gh-pages`.
4. To see the page on your computer, run `python3 -m http.server` in the folder `shacl12-test-suite` and open <http://localhost:8000/reports-srl.html>.
5. Open a pull request in w3c/data-shapes.
6. Restore the version of the test suite that rudof uses in its tests:

   ```sh
   git submodule update rudof_rl/tests/data-shapes
   ```

The report has the version and the commit of rudof, and the commit of the test suite. If the sources of rudof have changes that are not in a commit, the name of rudof ends with `-dirty`. Commit your changes before you write the report.

`-p earl-failed` writes a smaller report that has only the failed tests. Do not send this report to the W3C.

### Options

| Option | Description |
| --- | --- |
| `-s`, `--suite <FOLDER>` | The root folder of the test suite. It has the file `manifest-sparql-rl.ttl`. |
| `-c`, `--config <FILE>` | The configuration file. The default is [`srl_testsuite/config.toml`](./config.toml). |
| `-p`, `--print-result-mode <MODE>` | What to show. The next table has the modes. |
| `-e`, `--entry <NAME>` | Run only this test or folder. You can repeat it. |
| `-x`, `--run-mode <MODE>` | `collect-errors` runs all the tests (default). `fail-first-error` stops after the first failed test. |
| `-o`, `--output-file <FILE>` | Write the output to a file. |

| Mode | Output |
| --- | --- |
| `basic` | The number of tests with each result, in one line. |
| `summary` | The results of each directory (default). |
| `failed-simple` | The names of the failed tests. |
| `failed` | The failed tests, with a short reason. |
| `detail` | All the information of the failed tests, or of the tests that `-e` selects. |
| `passed` | The names of the passed tests. |
| `untested` | The tests that did not run, with the reason. |
| `all` | The result of every test. |
| `earl` | The EARL report, in Turtle. |
| `earl-failed` | The EARL report with only the failed tests. |

The configuration file has the default value of `suite`. It also has two lists:

- `excluded_entries` has the tests that the runner does not execute. They are untested in the results.
- `single_entries` has the only tests that the runner executes. `-e` replaces this list.

## Regression tests

The runner does not stop with an error if a test of the suite fails. The regression test is in the `rudof_rl` crate, and it uses this runner. It compares the results with the known failures in [`rudof_rl/tests/known_failures.txt`](../rudof_rl/tests/known_failures.txt):

```sh
cargo test -p rudof_rl --test sparql_rl_testsuite
```

## Internals

| Module | Purpose |
| --- | --- |
| `manifest` | `read_entries` reads the manifests and gives the tests, with their type and their files. |
| `runner` | `run_entry` runs one test and gives a `TestOutcome`. |
| `suite` | `TestSuite` selects and runs the tests of the suite. |
| `run_result` | `SuiteRunResult` has the results of a run. |
| `print_result_mode` | Shows the results as text. |
| `earl` | Writes the results as an EARL report, with [`rudof_earl`](https://crates.io/crates/rudof_earl). |
| `config`, `run_mode` | The configuration file and the options of the command line. |

The tests of the crate use the small suite in `tests/fixtures/suite`:

```sh
cargo test -p srl_testsuite
```

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

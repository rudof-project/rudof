# shex_testsuite

A runner for the [ShEx test suite](https://github.com/shexSpec/shexTest). It runs the validation, schema and negative syntax tests against the rudof ShEx implementation, and reports the results.

This crate is part of [rudof](https://github.com/rudof-project/rudof). It is not published to crates.io.

## Setup

The test suite is a git submodule in `shex_testsuite/shexTest`. Run this command in the repository root:

```sh
git submodule update --init --recursive
```

## Tests for RDF 1.2

The folder `shex_testsuite/shexTest-rdf12` contains tests for the RDF 1.2 features of ShEx: triple terms, reifiers, triples that are not asserted, and base directions. The [README](shexTest-rdf12/README.md) of that folder describes them. These tests are not a submodule.

Run them with this command:

```sh
cargo test -p shex_testsuite --test rdf12_suite
```

The files in `shex_testsuite/tests/rdf12` list the tests that fail now. The command reports an error if a different test fails, or if a test in the list passes. Update the lists after a change:

```sh
UPDATE_BASELINE=1 cargo test -p shex_testsuite --test rdf12_suite
```

## Usage

Run the validation tests. With no options, the runner uses `shex_testsuite/shexTest/validation/manifest.jsonld` and prints a summary:

```sh
cargo run -p shex_testsuite
```

```text
Passed: 1195, Failed: 0, Skipped: 0, Not implemented: 0
```

Make sure that the well-formed schemas are read, and show the failed tests:

```sh
cargo run -p shex_testsuite -- -m shex_testsuite/shexTest/schemas/manifest.jsonld -f schemas -p failed
```

Run one test by name:

```sh
cargo run -p shex_testsuite -- -m shex_testsuite/shexTest/validation/manifest.jsonld -e nPlus1
```

Run the tests that have a trait. Write the name of the trait without a prefix:

```sh
cargo run -p shex_testsuite -- -m shex_testsuite/shexTest/validation/manifest.jsonld -t TriplePattern
```

Run the tests with the ShExC schemas (`shexc`) or the ShExJ schemas (`shexj`):

```sh
cargo run -p shex_testsuite -- -p failed-simple --shex_syntax shexc
```

## Options

```text
Usage: shex_testsuite [OPTIONS]

Options:
  -m, --manifest <Manifest FILE (.jsonld)>
          Name of Manifest file [default: shex_testsuite/shexTest/validation/manifest.jsonld]
  -c, --config <Config file>
          [default: shex_testsuite/config.toml]
  -x, --run_mode <MANIFEST_RUN_MODE>
          [default: collect-errors] [possible values: collect-errors, fail-first-error]
  -f, --manifest_mode <MANIFEST_MODE>
          [possible values: schemas, validation, negative-syntax, negative-structure]
  -s, --shex_syntax <SHEX_SYNTAX>
          [possible values: shexj, shexc]
  -p, --print_result_mode <PRINT_RESULT_MODE>
          [default: basic] [possible values: basic, failed-simple, failed, passed, not-implemented, all, traits-failed, traits-failed-names, traits-failed-skipped-names, traits-passed-and-failed]
  -e, --entry <Entry names>

  -t, --trait <Trait names>

  -h, --help
          Print help
  -V, --version
          Print version
```

The `config.toml` file sets the default manifest mode and ShEx syntax, and lists the tests that the runner excludes.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

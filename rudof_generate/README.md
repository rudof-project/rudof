# rudof_generate

[![crates.io](https://img.shields.io/crates/v/rudof_generate.svg)](https://crates.io/crates/rudof_generate)
[![docs.rs](https://img.shields.io/docsrs/rudof_generate)](https://docs.rs/rudof_generate)

A synthetic data generator. It creates data that conforms to ShEx, SHACL or PG-Schema schemas, as RDF or as a property graph.

- It reads ShEx, SHACL and PG-Schema into one intermediate representation. Equivalent schemas generate the same graph from the same seed.
- It writes RDF (Turtle, N-Triples) and property graphs (`.pg`, with a type map), and the RDF copy of a property graph.
- The data is valid by default: minimum cardinalities are always respected. Each run can write the ShapeMap or type map of the generated nodes, to validate them.
- The `[violations]` configuration section breaks a share of the entities on purpose. The generator also writes the results that a correct validator must report.
- The `fill` setting controls the optional properties. A target coherence makes the generator search for a given level of structure.
- Runs are reproducible and parallel: the same seed gives the same graph with any number of threads.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

Most users run the generator through the `rudof generate` command:

```sh
cargo install rudof_cli
```

To use it as a library, add the crate:

```sh
cargo add rudof_generate
```

The crate also builds a standalone `rudof_generate` binary with the main options (`--schema`, `--config`, `--output`, `--entities`, `--seed`, `--parallel`).

## Usage

```sh
rudof generate --schema examples/simple.shex --entities 100 --output-file data.ttl
rudof generate --generator-config rudof_generate/examples/configs/basic.toml \
  --schema rudof_generate/examples/schemas/basic/person.shex
```

The [generate page](https://rudof-project.github.io/rudof/cli_usage/generate.html) of the user manual describes all the options, the configuration file, the output files and the supported schema features. In Rust, use `Rudof::generate_data` from [`rudof_lib`](https://crates.io/crates/rudof_lib), as the [generation page](https://rudof-project.github.io/rudof/library/rust/generation.html) of the manual shows. The [examples folder](https://github.com/rudof-project/rudof/tree/master/rudof_generate/examples) has schemas and configuration files.

## Configuration

The generator reads TOML or JSON configuration files with `version = 2`. Pass one with
`--generator-config`. Command-line options override matching values. The
[configuration examples](./examples/configs/) cover the available options.

```toml
version = 2

[run]
seed = 42
scale = { entities = 100 }

[output]
dir = "out"
formats = ["turtle"]
```

## Documentation

See the [API reference](https://docs.rs/rudof_generate) for all public types and functions.

## Internals

| Module | Content |
| --- | --- |
| `config/` | The configuration. `v2.rs` parses and validates a file. `mod.rs` holds the values that the engine reads (`GeneratorConfig`). |
| `adapters/` | The ShEx, SHACL and PG-Schema readers, which produce the intermediate representation. |
| `ir/` | The intermediate representation. |
| `engine/` | The two-phase generator: first entities, then references. |
| `values/` | The value generators. |
| `violations/` | The mutation operators, and the report of the results that must fail. |
| `metrics/` | Coherence and the conformance metrics (`ConformanceMetrics`, `TranslationMetrics`). |
| `sinks/` | The RDF and property graph writers. |

The conformance tests in `tests/conformance/` use the files in `examples/`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

# shex_validation

[![crates.io](https://img.shields.io/crates/v/shex_validation.svg)](https://crates.io/crates/shex_validation)
[![docs.rs](https://img.shields.io/docsrs/shex_validation)](https://docs.rs/shex_validation)

A validator for [ShEx](https://shex.io/) (Shape Expressions). It validates RDF data against a ShEx schema. A ShapeMap selects the node and shape pairs to validate. The result is a ShapeMap with the reason for each result.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add shex_validation
```

## Usage

Most users run ShEx validation through [`rudof_lib`](https://crates.io/crates/rudof_lib) or the `rudof shex-validate` command. The [shex-validate page](https://rudof-project.github.io/rudof/cli_usage/shex_validate.html) of the user manual describes the command.

| Item | Purpose |
| --- | --- |
| `Validator` | Validates RDF data against a compiled schema (`SchemaIR` from `shex_ast`). |
| `ValidatorConfig` | The validator configuration, for example the maximum number of steps and the sinks for the triples that the validator reads. |
| `ShExConfig` | The configuration of the ShEx schema reader. |
| `Reason`, `ValidatorError` | Why a node conforms or does not conform to a shape. |

## Documentation

See the [API reference](https://docs.rs/shex_validation) for all public types and functions.

## Internals

- The `engine` module runs the validation. It uses the `rbe` crate to match the triples of a node against the triple expressions of a shape. It caches the results with the `rudof_typing` crate.
- The `partition`, `k_partitions` and `class_partitions` modules implement the partition search for `EXTENDS`. The [feasibility model](https://github.com/rudof-project/rudof/blob/master/dev-docs/shex/feasibility-model.md) design document describes it.
- The `reified` module reads the reifiers of the graph, for [ShEx for RDF 1.2](https://rudof-project.github.io/rudof/guides/shex-rdf12.html). The validator uses it only if the schema has reifier blocks or `NONASSERTED`.
- The validator can send the triples that it reads, and the valid and invalid subgraphs, to [`rudof_rdf_sink`](https://crates.io/crates/rudof_rdf_sink) sinks.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

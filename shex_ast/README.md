# shex_ast

[![crates.io](https://img.shields.io/crates/v/shex_ast.svg)](https://crates.io/crates/shex_ast)
[![docs.rs](https://img.shields.io/docsrs/shex_ast)](https://docs.rs/shex_ast)

The abstract syntax of [ShEx](https://shex.io/) (Shape Expressions), with parsers and printers for its syntaxes and for ShapeMaps. It follows the [ShEx specification](https://shex.io/shex-semantics/).

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add shex_ast
```

## Usage

| Module | Content |
| --- | --- |
| `ast` | The abstract syntax of a ShEx schema (`Schema`), which matches ShExJ. |
| `compact` | The ShExC parser (`ShExParser`) and printer (`ShExFormatter`), and the ShapeMap parser (`ShapeMapParser`). |
| `shexr` | Reads and writes the RDF form of ShEx (ShExR). |
| `ir` | The compiled form of a schema (`SchemaIR`) that the validator uses. |
| `shapemap` | Query and result ShapeMaps, for example `ResultShapeMap`. |
| `shexpath` | ShExPath support. It re-exports the [`shape_path`](https://crates.io/crates/shape_path) crate and adds `shexj` and `shexj_document`, which write a schema as the ShExJ document that a path uses. |
| `materialize` | Support for building RDF graphs from a schema and semantic action state. |
| `node`, `pred` | The node and predicate types that the validator uses. |

To validate RDF data against a schema, use the `shex_validation` or `rudof_lib` crate.

The [ShEx page](https://rudof-project.github.io/rudof/cli_usage/shex.html) of the user manual shows the `rudof shex` command.

## Documentation

See the [API reference](https://docs.rs/shex_ast) for all public types and functions.

## Internals

The internal representation in `ir` resolves shape labels to indexes, imports and `EXTENDS`. The [feasibility model](https://github.com/rudof-project/rudof/blob/master/dev-docs/shex/feasibility-model.md) design document describes how `EXTENDS` alternatives are resolved.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

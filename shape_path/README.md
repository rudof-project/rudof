# shape_path

[![crates.io](https://img.shields.io/crates/v/shape_path.svg)](https://crates.io/crates/shape_path)
[![docs.rs](https://img.shields.io/docsrs/shape_path)](https://docs.rs/shape_path)

An implementation of [ShExPath](https://shexspec.github.io/spec/ShExPath), a path language that addresses the elements of a ShEx schema.

A path such as `@<#IssueShape>~:category` selects elements of a schema: shape expressions, triple constraints, value sets, annotations and more. The evaluator works on the ShExJ form of the schema. Each selected element comes with its location in that document as a JSON Pointer.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add shape_path
```

## Usage

| Item | Purpose |
| --- | --- |
| `ShExPath` | The abstract syntax of a path. It follows the grammar of the specification. |
| `ShExPathParser` | Reads a path and resolves its IRIs with a base and a prefix map. |
| `ShExJDocument` | A schema in ShExJ (a `serde_json::Value`) with its prefixes and base. It evaluates paths and returns the selected `ShExPathItem`s, each with its `Location`. |
| `SchemaPath` | The path of a shape expression or a triple constraint, in the short form (`@:S~:p`). ShEx validation errors use it to show where a failure is. |

To evaluate a path against a parsed ShEx schema, use `shex_ast::shexpath`. It re-exports this crate and adds `shexj_document`, which makes a `ShExJDocument` from a schema.

The [ShExPath guide](https://rudof-project.github.io/rudof/using-rudof/shexpath.html) in the user manual describes the language, the `rudof shex-path` command, and the points that the specification leaves open.

## Documentation

See the [API reference](https://docs.rs/shape_path) for all public types and functions.

## Internals

- The crate depends on `prefixmap`, `rudof_iri`, `nom` and `serde_json`.
- It does not depend on `shex_ast`. `shex_ast` depends on it, because the compiled schema (`SchemaIR::path_of`) returns `SchemaPath` values.
- `shex_validation` and `rudof_lib` also use it.
- The parser has its own copy of the ShExC IRI terminals (`IRIREF`, `PNAME_NS`, `PNAME_LN`). Issue [#970](https://github.com/rudof-project/rudof/issues/970) tracks one shared copy for both parsers.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

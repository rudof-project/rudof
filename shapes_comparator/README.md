# shapes_comparator

[![crates.io](https://img.shields.io/crates/v/shapes_comparator.svg)](https://crates.io/crates/shapes_comparator)
[![docs.rs](https://img.shields.io/docsrs/shapes_comparator)](https://docs.rs/shapes_comparator)

Compares two shapes, also across shape languages. The crate converts each shape to [CoShaMo](https://crates.io/crates/coshamo), the Common Shapes Model, and reports the properties that the shapes share and the properties that are different.

This crate is part of [rudof](https://github.com/rudof-project/rudof). It is a prototype, and its API can change.

## Installation

```sh
cargo add shapes_comparator
```

## Usage

The `rudof compare` command uses this crate. The [compare page](https://rudof-project.github.io/rudof/cli_usage/compare.html) of the user manual has examples.

| Item | Purpose |
| --- | --- |
| `CoShaMoConverter` | Selects a shape of a ShEx or SHACL schema and converts it to CoShaMo. |
| `ShaCo` | The result of a comparison: equal properties, properties with different cardinalities or value constraints, and properties only in the first or second shape. |
| `CompareSchemaMode` | The input language: ShEx, SHACL or a SPARQL service description. |
| `CompareSchemaFormat` | The input format, for example ShExC, ShExJ or Turtle. |
| `ComparatorConfig` | The comparator configuration. |

## Documentation

See the [API reference](https://docs.rs/shapes_comparator) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

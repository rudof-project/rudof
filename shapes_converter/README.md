# shapes_converter

[![crates.io](https://img.shields.io/crates/v/shapes_converter.svg)](https://crates.io/crates/shapes_converter)
[![docs.rs](https://img.shields.io/docsrs/shapes_converter)](https://docs.rs/shapes_converter)

Converters between RDF data modeling languages, and from shapes to other representations such as HTML, UML and SPARQL.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add shapes_converter
```

## Usage

| Conversion | Converter | Configuration |
| --- | --- | --- |
| SHACL to ShEx | `Shacl2ShEx` | `Shacl2ShExConfig` |
| DCTAP to ShEx | `Tap2ShEx` | `Tap2ShExConfig` |
| ShEx to SPARQL | `ShEx2Sparql` | `ShEx2SparqlConfig` |
| ShEx to UML (PlantUML or Graphviz) | `ShEx2Uml` | `ShEx2UmlConfig` |
| ShEx to HTML pages | `ShEx2Html` | `ShEx2HtmlConfig` |
| SPARQL service description to MIE | `Service2Mie` | `Service2MieConfig` |

`ConverterConfig` groups the configuration of all the converters.

The `rudof convert` command uses this crate. The [convert page](https://rudof-project.github.io/rudof/cli_usage/convert.html) of the user manual lists the supported input and output combinations.

## Documentation

See the [API reference](https://docs.rs/shapes_converter) for all public types and functions.

## Internals

- UML diagrams use the [`rudof_viz`](https://crates.io/crates/rudof_viz) diagram model, so they render with PlantUML or Graphviz.
- HTML pages use [MiniJinja](https://crates.io/crates/minijinja) templates. You can replace the default templates with your own templates folder.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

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
| ShEx to SHACL | `ShEx2Shacl` | |
| SHACL targets to a ShEx shape map | `Targets2ShapeMap` | |
| ShEx shape map to SHACL targets | `ShapeMap2Targets` | |
| DCTAP to ShEx | `Tap2ShEx` | `Tap2ShExConfig` |
| ShEx to SPARQL | `ShEx2Sparql` | `ShEx2SparqlConfig` |
| ShEx to UML (PlantUML or Graphviz) | `ShEx2Uml` | `ShEx2UmlConfig` |
| ShEx to HTML pages | `ShEx2Html` | `ShEx2HtmlConfig` |
| CoShaMo to SPARQL | `CoShaMo2Sparql` | `ShEx2SparqlConfig` |
| CoShaMo to UML (PlantUML or Graphviz) | `CoShaMo2Uml` | `ShEx2UmlConfig` |
| CoShaMo to HTML pages | `CoShaMo2Html` | `ShEx2HtmlConfig` |
| SPARQL service description to MIE | `Service2Mie` | `Service2MieConfig` |

`ConverterConfig` groups the configuration of all the converters.

The `rudof convert` command uses this crate. The [convert page](https://rudof-project.github.io/rudof/cli_usage/convert.html) of the user manual lists the supported input and output combinations.

## Targets and shape maps

ShEx and SHACL select the nodes to validate in different ways. A ShEx schema has a separate shape map, and a SHACL shape has targets. To keep the behavior of a schema, convert both parts:

| SHACL target | Node selector of the shape map |
| --- | --- |
| `sh:targetNode :n` | `:n` |
| `sh:targetClass :C`, or a shape that is a class | A SPARQL query with `rdf:type/rdfs:subClassOf*` |
| `sh:targetSubjectsOf :p` | `{ FOCUS :p _ }` |
| `sh:targetObjectsOf :p` | `{ _ :p FOCUS }` |

`ShapeMap2Targets` also converts `{ FOCUS a :C }` to `sh:targetClass :C`. Other targets and node selectors are errors, for example `sh:targetWhere`, blank nodes and other SPARQL queries.

`rdfs:label` and `rdfs:comment` annotations in ShEx become `sh:name` and `sh:description` in SHACL. The conversion from SHACL does the opposite.

If the data has `rdfs:subClassOf` triples, two conversions can change the result, because SHACL uses these triples and ShEx does not:

- `{ FOCUS a :C }` selects the direct instances of `:C`. `sh:targetClass :C` also selects the instances of its subclasses.
- `EXTRA a { a [ :C ] }` accepts the direct instances of `:C`. `sh:class :C` also accepts the instances of its subclasses.

## Documentation

See the [API reference](https://docs.rs/shapes_converter) for all public types and functions.

## Internals

- All the conversions of schemas use [`coshamo`](https://crates.io/crates/coshamo), a common model of ShEx, SHACL and DCTAP. The conversions from ShEx to SPARQL, UML and HTML first convert the schema to this model. Its README lists the supported features.
- `tests/conformance` has a manifest of tests with schemas, shape maps and data. Each test checks that the same nodes fail before and after a conversion. `cargo test -p shapes_converter --test conformance` also runs the ShEx test suite and the Core tests of the SHACL test suite. These tests compare the results with the declared ones. rudof skips the ShEx tests that it cannot convert. The test file lists the SHACL tests that rudof cannot convert.
- UML diagrams use the [`rudof_viz`](https://crates.io/crates/rudof_viz) diagram model, so they render with PlantUML or Graphviz.
- HTML pages use [MiniJinja](https://crates.io/crates/minijinja) templates. You can replace the default templates with your own templates folder.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

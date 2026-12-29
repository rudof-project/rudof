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

All the conversions of schemas have two steps. First, convert the schema to a CoShaMo model with the [`coshamo`](https://crates.io/crates/coshamo) crate. Then, convert the model to the output:

| Language | To CoShaMo | From CoShaMo | Configuration |
| --- | --- | --- | --- |
| ShEx | `coshamo::ShEx2CoShaMo` | `coshamo::CoShaMo2ShEx` | `Shacl2ShExConfig` |
| SHACL | `coshamo::Shacl2CoShaMo` | `coshamo::coshamo2shacl` | |
| DCTAP | `Tap2ShExConfig::to_coshamo_converter` | `coshamo::coshamo2dctap` | `Tap2ShExConfig` |
| SPARQL | | `CoShaMo2Sparql` | `ShEx2SparqlConfig` |
| UML (PlantUML, Graphviz or HTML) | `Uml2CoShaMo`, from PlantUML | `CoShaMo2Uml` | `ShEx2UmlConfig` |
| HTML pages | | `CoShaMo2Html` | `ShEx2HtmlConfig` |

For example, this function makes a diagram of a ShEx schema. `with_outline` skips the constraints that the model does not have:

```rust
use coshamo::{ConversionOptions, ShEx2CoShaMo};
use rudof_viz::{DiagramScope, VizConfig};
use shapes_converter::{CoShaMo2Uml, ShEx2UmlConfig};
use shex_ast::Schema;

fn diagram(schema: &Schema) -> Result<String, Box<dyn std::error::Error>> {
    let options = ConversionOptions::new().with_outline(true);
    let model = ShEx2CoShaMo::new(options).convert(schema)?;
    let mut uml = CoShaMo2Uml::new(&ShEx2UmlConfig::default());
    uml.convert(&model)?;
    let mut plantuml = Vec::new();
    uml.as_plantuml(&mut plantuml, &DiagramScope::all(), &VizConfig::default())?;
    Ok(String::from_utf8(plantuml)?)
}
```

`Uml2CoShaMo` is the opposite conversion. This function reads the PlantUML source that the previous one writes:

```rust
use coshamo::CoShaMo;
use rudof_viz::read_plantuml;
use shapes_converter::Uml2CoShaMo;

fn model(plantuml: &str) -> Result<CoShaMo, Box<dyn std::error::Error>> {
    Ok(Uml2CoShaMo::new().convert(&read_plantuml(plantuml)?)?)
}
```

The model is the same, but the diagram does not have its annotations.

For a conversion between ShEx and SHACL, use `with_conformance_only`. It skips only what does not change which nodes conform to a shape.

The crate also has these converters:

| Conversion | Converter | Configuration |
| --- | --- | --- |
| SHACL targets to a ShEx shape map | `Targets2ShapeMap` | |
| ShEx shape map to SHACL targets | `ShapeMap2Targets` | |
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

- The README of [`coshamo`](https://crates.io/crates/coshamo) lists the features that the model supports.
- `tests/conformance` has a manifest of tests with schemas, shape maps and data. Each test checks that the same nodes fail before and after a conversion. `cargo test -p shapes_converter --test conformance` also runs the ShEx test suite and the Core tests of the SHACL test suite. These tests compare the results with the declared ones. rudof skips the ShEx tests that it cannot convert. The test file lists the SHACL tests that rudof cannot convert. The tests in `tests/conformance/rdf12` convert ShEx schemas with RDF 1.2 features to SHACL, and to CoShaMo and back.
- `tests/uml` has a manifest with pairs of CoShaMo models and UML diagrams in PlantUML. `cargo test -p shapes_converter --test uml` converts each one to the other. The comparison ignores the order and the names of the boxes. It also draws and reads back every model of the test suite of `coshamo`, with and without `collapse_expressions`. To add a test, write a `.yaml` file and a `.puml` file, and add an entry to `manifest.jsonld`.
- UML diagrams use the [`rudof_viz`](https://crates.io/crates/rudof_viz) diagram model, so they render with PlantUML or Graphviz.
- HTML pages use [MiniJinja](https://crates.io/crates/minijinja) templates. You can replace the default templates with your own templates folder.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

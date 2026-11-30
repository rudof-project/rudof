# rudof_viz

[![crates.io](https://img.shields.io/crates/v/rudof_viz.svg)](https://crates.io/crates/rudof_viz)
[![docs.rs](https://img.shields.io/docsrs/rudof_viz)](https://docs.rs/rudof_viz)

Visualization primitives for rudof that do not depend on one rendering tool. The crate defines a small diagram model (boxes, connectors, styles) and the renderer traits that a backend implements. It has two backends: PlantUML and Graphviz.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_viz
```

## Usage

Build a `model::Diagram`, then render it with the engine that you select at runtime:

- `render_with_engine` returns the diagram source text (PlantUML or DOT).
- `render_image_with_engine` runs the external tool and writes an SVG or PNG image.

The image output needs the external tool on the machine:

| Engine | `VizEngine` value | External tool |
| --- | --- | --- |
| PlantUML (default) | `VizEngine::PlantUml` | `java -jar plantuml.jar` |
| Graphviz | `VizEngine::GraphViz` | `dot` |

In the rudof command line tool, the `--viz-engine` option selects the engine. The [convert command page](https://rudof-project.github.io/rudof/cli_usage/convert.html) shows examples.

## Documentation

See the [API reference](https://docs.rs/rudof_viz) for all public types and functions.

## Internals

### Purpose

RDF graph visualization (in `rudof_rdf`) and ShEx to UML visualization (in `shapes_converter`) share one diagram model and one set of styles. A new rendering technology goes in one place, without changes to those two crates.

The crate has no dependency on other rudof crates. It uses `serde`, `thiserror` and, on targets other than WebAssembly, `tempfile`.

### Modules

| Module | Content |
| --- | --- |
| `style` | `Color`, `LineStyle`, `BoxStyle`, `ArrowStyle`, and `StyleRule`/`StyleSheet`. The RDF visualizer matches the stereotype of a box against the style sheet. |
| `model` | `Diagram`, `DiagramBox`, `Connector`, `ClassSkin` and `DiagramScope`. |
| `render` | The `DiagramRenderer` and `ExternalToolRenderer` traits, and the shared `RenderError` type. |
| `backends` | `plantuml::PlantUmlBackend` and `graphviz::GraphVizBackend`. |
| `engine` | `VizEngine` and the two dispatch functions `render_with_engine` and `render_image_with_engine`. |

Model details:

- `Diagram` holds boxes, connectors, a `StyleSheet` and optional presentation hints (`direction`, `line_type`, `hide_empty_members`, `hide_circles`, `shadowing`, `class_skin`). A backend ignores a hint that it cannot show. For example, Graphviz ignores `shadowing`.
- `DiagramBox` is one node. It has an id, a `Shape` (`Rectangle`, `Cloud` or `Class`) and a title. Optional fields are an `href`, a stereotype and, for `Class` boxes, a list of attribute lines.
- `Connector` is one edge. It has a source, a target and a `ConnectorKind` (`Association` or `Generalization`). Optional fields are a label, an `ArrowStyle` and a target decoration, for example the ShEx cardinality `0..*`.
- `ClassSkin` holds the default colors of `Class` boxes. Both backends read it, so a UML diagram looks the same with either engine.
- `DiagramScope` is `All` or `Neighs(title)`. `Diagram::scoped` limits a diagram to one box and its direct neighbors. The `-l`/`--shape-label` option of `rudof shex` and `rudof convert` uses it.

Backend details:

- `PlantUmlBackend` writes `@startuml` … `@enduml` source. `Class` boxes become `class` blocks, and `Rectangle` and `Cloud` boxes become `rectangle` and `cloud` elements.
- `GraphVizBackend` writes a `digraph`. `Class` boxes become HTML-like `<TABLE>` labels, `Rectangle` boxes become `shape=box`, and `Cloud` boxes become `shape=ellipse`, because Graphviz has no cloud shape.
- `ExternalToolRenderer::render_image` has a default implementation. It writes the diagram to a temporary file, runs the tool, and copies the result to the writer. A backend implements only `build_command` and `output_file_name`.

### Hyperlinks

`rudof_rdf` and `shapes_converter` put PlantUML hyperlinks (`[[url text]]`) directly in some labels. `PlantUmlBackend` keeps them. `GraphVizBackend` removes them, because Graphviz supports links only on a whole cell or table. It keeps the first URL as the `URL`/`HREF` attribute. A line with several links keeps only its first link in Graphviz output. This limitation is deliberate.

### Add a backend

1. Add a type in `rudof_viz::backends` that implements `DiagramRenderer`. For image output, also implement `ExternalToolRenderer`. Use `backends/graphviz.rs` as an example.
2. Add a `VizEngine` variant and a `match` arm in the two dispatch functions of `engine.rs`.
3. Add the matching CLI enum variant in `rudof_cli`, with the `cli_wrapper!` macro.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

# rudof_viz

[![crates.io](https://img.shields.io/crates/v/rudof_viz.svg)](https://crates.io/crates/rudof_viz)
[![docs.rs](https://img.shields.io/docsrs/rudof_viz)](https://docs.rs/rudof_viz)

Visualization primitives for rudof that do not depend on one rendering tool. The crate defines a small diagram model (boxes, connectors, styles) and the renderer traits that a backend implements. It has five backends. PlantUML and Graphviz write diagram source and images. D3, Cytoscape.js and JointJS write interactive HTML pages.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_viz
```

## Usage

Build a `model::Diagram`, then render it with the engine that you select at runtime:

- `render_with_engine` returns the diagram source text (PlantUML or DOT), or the HTML page of an interactive engine.
- `render_image_with_engine` runs the external tool and writes an SVG or PNG image.
- `render_html_with_engine` writes a standalone, interactive HTML page. It fails for an engine that is not interactive.

The image output needs the external tool on the machine:

| Engine | `VizEngine` value | External tool |
| --- | --- | --- |
| PlantUML (default) | `VizEngine::PlantUml` | `java -jar plantuml.jar` |
| Graphviz | `VizEngine::GraphViz` | `dot` |

The interactive engines need no external tool, and they also work on WebAssembly:

| Engine | `VizEngine` value | Library that the page loads |
| --- | --- | --- |
| D3 (default for HTML) | `VizEngine::D3` | `d3@7.9.0` |
| Cytoscape.js | `VizEngine::Cytoscape` | `cytoscape@3.30.2` |
| JointJS | `VizEngine::JointJs` | `@joint/core@4.0.4` |

The page loads the library from the jsDelivr CDN. To use a local copy, create the backend with `D3Backend::new(url)`, `CytoscapeBackend::new(url)` or `JointJsBackend::new(url)`. In the page, the user drags the boxes, zooms with the mouse wheel and pans the background. A double click on a box opens its link.

`VizConfig` sets how a diagram looks: the layout, the shape of the connectors, the direction and the spacing. Its `d3` field holds the settings that only D3 uses. Every backend reads `VizConfig`. Pass it with the `with_config` method of a backend, or to `render_with_config`, `render_image_with_config` or `render_html_with_config`:

```rust
use rudof_viz::{EdgeShape, Layout, VizConfig, VizEngine, render_html_with_config};

let config = VizConfig { layout: Layout::Layered, edges: Some(EdgeShape::Orthogonal), ..VizConfig::default() };
render_html_with_config(&diagram, VizEngine::D3, &config, &mut writer)?;
```

The `layered`, `circular` and `radial` layouts run Graphviz in the web browser. The page loads [`@hpcc-js/wasm-graphviz`](https://www.npmjs.com/package/@hpcc-js/wasm-graphviz), which is Graphviz compiled to WebAssembly. To use a local copy, call `D3Backend::with_graphviz_url(url)`. In `rudof_lib`, `VizConfig` is the `[viz]` table of the configuration file, and `D3Config` is its `[viz.d3]` table.

In the rudof command line tool, the `--viz-engine` option selects the engine. The [convert command page](https://rudof-project.github.io/rudof/cli_usage/convert.html) shows examples.

## Documentation

See the [API reference](https://docs.rs/rudof_viz) for all public types and functions.

## Internals

### Purpose

RDF graph visualization (in `rudof_rdf`) and ShEx to UML visualization (in `shapes_converter`) share one diagram model and one set of styles. A new rendering technology goes in one place, without changes to those two crates.

The crate has no dependency on other rudof crates. It uses `serde`, `serde_json` (for the data of the HTML pages), `thiserror` and, on targets other than WebAssembly, `tempfile`.

### Modules

| Module | Content |
| --- | --- |
| `config` | `VizConfig`, `D3Config`, `Layout` and `EdgeShape`: how a diagram looks. |
| `style` | `Color`, `LineStyle`, `BoxStyle`, `ArrowStyle`, and `StyleRule`/`StyleSheet`. The RDF visualizer matches the stereotype of a box against the style sheet. |
| `model` | `Diagram`, `DiagramBox`, `Connector`, `ClassSkin` and `DiagramScope`. |
| `render` | The `DiagramRenderer` and `ExternalToolRenderer` traits, and the shared `RenderError` type. |
| `backends` | `plantuml::PlantUmlBackend`, `graphviz::GraphVizBackend`, `d3::D3Backend`, `cytoscape::CytoscapeBackend` and `jointjs::JointJsBackend`. |
| `engine` | `VizEngine` and the dispatch functions `render_with_engine`, `render_image_with_engine` and `render_html_with_engine`. |

Model details:

- `Diagram` holds boxes, connectors, a `StyleSheet` and optional presentation hints (`direction`, `line_type`, `hide_empty_members`, `hide_circles`, `shadowing`, `class_skin`). A backend ignores a hint that it cannot show. For example, Graphviz ignores `shadowing`.
- `DiagramBox` is one node. It has an id, a `Shape` and a title. Optional fields are an `href`, a stereotype and, for `Class` and `Untitled` boxes, a list of compartments. `DiagramBox::with_sections` also draws a line between the compartments in the interactive pages.
- `Untitled` is a class without a title. `Hexagon`, `Barrel`, `Ellipse` and `RoundedRectangle` are for operators, such as `AND`. `Text` has no border.
- A `Triple` box is an RDF triple term drawn as one compound box. `DiagramBox::triple` creates it from `TripleParts`: the ids of the subject and object boxes, the predicate label, an optional predicate `href`, and a `TripleOutline` (`Rectangle` or `Cloud`). The subject and object boxes can be triple boxes too. A box can be part of several triple boxes, and it is still one box. Backends that can only nest boxes call `Diagram::nesting`. The `Nesting` gives the triple box that holds each box, and tells which triple boxes are flat. A flat triple box does not hold its parts, because another triple box holds one of them already. `Diagram::top_level_boxes` gives the boxes that no triple box holds.
- A `Group` box is a figure around any number of other boxes, for example the triples of a named graph. `DiagramBox::group` creates it from `GroupParts`: the ids of the members and a `TripleOutline`. A box must be a member of one group only. `Diagram::held_boxes` gives the boxes directly inside a triple or group box. `DiagramBox::with_host` puts a small box on the border of a triple or group box.
- `Diagram::append` adds the boxes and the connectors of another diagram, with new ids.
- A `StyleRule` can set a `LineStyle` for the outline of the boxes with its stereotype, for example `Dashed`.
- `Connector` is one edge. It has a source, a target and a `ConnectorKind` (`Association`, `Generalization` or `Line`, which has no arrow). Optional fields are a label, an `ArrowStyle` and a target decoration, for example the ShEx cardinality `0..*`.
- `ClassSkin` holds the default colors of `Class` boxes. Both backends read it, so a UML diagram looks the same with either engine.
- `DiagramScope` is `All` or `Neighs(title)`. `Diagram::scoped` limits a diagram to one box and its direct neighbors. The operators and the `Untitled` boxes are a part of the connector, so the result also has the boxes at their other side. The `-l`/`--shape-label` option of `rudof shex` and `rudof convert` uses it.

Backend details:

- `PlantUmlBackend` writes `@startuml` … `@enduml` source. `Class` boxes become `class` blocks, and `Rectangle` and `Cloud` boxes become `rectangle` and `cloud` elements. A `Triple` box becomes a `rectangle` or `cloud` container with the subject, the object and a horizontal `->` arrow inside. A flat `Triple` box is a small box with the predicate, with a dashed line from the subject and a dashed arrow to the object.
- `GraphVizBackend` writes a `digraph`. `Class` boxes become HTML-like `<TABLE>` labels, `Rectangle` boxes become `shape=box`, and `Cloud` boxes become `shape=ellipse`, because Graphviz has no cloud shape. A `Triple` box becomes a cluster. A cloud outline becomes a cluster with rounded corners. Edges to a triple box end at the border of its cluster, with `compound=true` and `lhead` or `ltail`. A flat `Triple` box is a node with the predicate and dashed edges to its parts.
- The interactive pages draw a `Triple` box as a group behind its `members`, the subject and the object. A box can be a member of several groups, so groups can overlap. The page fits each group around its members. Dragging a group moves its members, and moving a member refits every group around it. The predicate is an edge between the members, and other connectors keep their real ends. A Graphviz layout makes a cluster only for the groups that `Diagram::nesting` lets hold their members.
- `D3Backend`, `CytoscapeBackend` and `JointJsBackend` share the private `backends::web` module. It converts the diagram to JSON and writes the page. The JSON goes in a `<script type="application/json">` element, with `<`, `>` and `&` escaped, so a label cannot break the page. Each backend adds only the JavaScript that draws the diagram. The three pages can use a Graphviz layout (see below). Without Graphviz, D3 uses a force simulation and Cytoscape.js uses its `cose` layout. JointJS has no layout in its core library, so its page places the boxes in layers. A box stays where the user drops it.
- `ExternalToolRenderer::render_image` has a default implementation. It writes the diagram to a temporary file, runs the tool, and copies the result to the writer. A backend implements only `build_command` and `output_file_name`.

### Graphviz layouts in the interactive pages

The interactive backends resolve every default of `VizConfig` in Rust and write the result in a second JSON element, `rudof-diagram-options`. With a Graphviz layout, the page does these steps:

1. It measures each box with the font of the browser.
2. It writes a DOT graph with boxes of that exact size, and runs Graphviz on it.
3. It reads the `json` output of Graphviz: the center of each box, the spline control points of each edge, and the label positions.
4. The library draws the boxes and the edges at those positions.

The shared script `backends::web` runs steps 1 to 3, so the three pages place the boxes in the same way. They differ in how they draw an edge:

- D3 draws the Graphviz path exactly.
- JointJS anchors the edge at the Graphviz end points and uses the bends as `vertices`.
- Cytoscape.js cannot draw a given path. It sets the end points, and gives the bends as `segment-weights` and `segment-distances`, relative to the centers of the boxes. It draws curves as `round-segments` through the bends.

An edge keeps its Graphviz route while both of its boxes stay where Graphviz put them. When the user drags a box, its edges use the simple shapes of the force layout. With `edges = "orthogonal"`, the labels are Graphviz `xlabel`s, because orthogonal routing ignores normal edge labels. If Graphviz cannot load, the page uses the force layout and adds a note to the help line.

Graphviz runs in the browser, not in Rust, for three reasons. The page knows the real size of the texts. The output works without a `dot` command. And `rudof_wasm` can use it.

### Colors and special characters in a text

A text can have a part in another color: `<color:#1F5F9F>CLOSED</color>`. `colored` writes it. Cytoscape.js draws only one color for each box, so its page ignores the colors.

`escape_markup` writes the characters of a text that are markup as `<U+005B>`. `plain_text` gives the text without markup, and `text_with_urls` gives each link as `<url>`.

### Read a diagram

`read_plantuml` reads the PlantUML source of a class diagram and returns a `Diagram`. It reads the subset of PlantUML that `PlantUmlBackend` writes, without the styles and without the triple boxes. The comments of the source are in `Diagram::comments`.

### Hyperlinks

`rudof_rdf` and `shapes_converter` put PlantUML hyperlinks (`[[url text]]`) directly in some labels. `PlantUmlBackend` keeps them. `GraphVizBackend` removes them, because Graphviz supports links only on a whole cell or table. It keeps the first URL as the `URL`/`HREF` attribute. The interactive backends also remove them, and keep the first URL of each text as its link. A line with several links keeps only its first link in Graphviz output. This limitation is deliberate.

### Add a backend

1. Add a type in `rudof_viz::backends` that implements `DiagramRenderer`. For image output, also implement `ExternalToolRenderer`. Use `backends/graphviz.rs` as an example. For an interactive HTML page, use `backends/d3.rs` as an example.
2. Add a `VizEngine` variant and a `match` arm in the dispatch functions of `engine.rs`. For an interactive engine, also update `VizEngine::is_interactive`.
3. Add the matching CLI enum variant in `rudof_cli`, with the `cli_wrapper!` macro.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

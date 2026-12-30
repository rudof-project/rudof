# shacl

[![crates.io](https://img.shields.io/crates/v/shacl.svg)](https://crates.io/crates/shacl)
[![docs.rs](https://img.shields.io/docsrs/shacl)](https://docs.rs/shacl)

A [SHACL](https://www.w3.org/TR/shacl/) (Shapes Constraint Language) validator for RDF data. The crate reads SHACL shapes graphs, compiles them, and validates RDF data in memory or on a SPARQL endpoint.

The project started as a Rust version of [SHACL-s](https://github.com/weso/shacl-s). It is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add shacl
```

| Feature | Default | Description |
| --- | --- | --- |
| `sparql` | yes | SHACL-SPARQL constraints, the `Sparql` validation mode and SPARQL inference rules. |
| `http-client` | no | Lets a `SERVICE` clause in an in-memory SHACL-SPARQL constraint reach the remote endpoint that it names. Native targets only. |

## Usage

Most users run SHACL validation through [`rudof_lib`](https://crates.io/crates/rudof_lib) or the `rudof shacl-validate` command. The [shacl-validate page](https://rudof-project.github.io/rudof/cli_usage/shacl_validate.html) of the user manual describes the command.

The crate has two validation engines. `ShaclValidationMode` selects one of them:

- `Native` is for in-memory graphs. Rust code evaluates the constraints. With the `sparql` feature, this mode also validates inline `sh:sparql` constraints. If the data is already in the process, use this mode.
- `Sparql` is for a remote SPARQL endpoint. The engine translates each constraint to SPARQL `SELECT` or `ASK` queries. If you cannot load the data graph in memory, use this mode. It needs the `sparql` feature.

### SHACL 1.2

The validator supports [SHACL 1.2 Core](https://www.w3.org/TR/shacl12-core/). The user manual has [an example of each new constraint](https://rudof-project.github.io/rudof/guides/shacl12-core.html). The [`shacl_testsuite`](https://github.com/rudof-project/rudof/tree/master/shacl_testsuite) runner shows the results of the W3C test suite.

### Inference rules

The `rules` module runs the [SHACL 1.2 inference rules](https://www.w3.org/TR/shacl12-rules/) of a shapes graph on in-memory data. `rules::infer` returns the inferred triples. `rules::infer_with` runs only the rules of some rule sets. `rules::entail` adds the inferred triples to the data graph. If the shapes graph has `sh:entailment sh:RulesEntailment`, call `entail` before the validation. Triple rules work without features. SPARQL rules need the `sparql` feature.

### SPARQL functions

The `sparql_functions` module evaluates the [SPARQL functions](https://www.w3.org/TR/shacl12-node-expr/#sparql-functions) of node expressions, such as `[ sparql:plus ( 38 4 ) ]`. Rust code evaluates the functions about terms, the logical functions and the comparisons of integers. The other functions run a SPARQL query, so they need the `sparql` feature.

### Custom node expression functions

The `node_functions` module supports the [custom functions](https://www.w3.org/TR/shacl12-node-expr/#custom-node-expressions) that a shapes graph declares with `sh:bodyExpression`. The parser reads the declarations and finds the properties of each call in them. `node_functions::Scope` has the variables and the arguments that an expression can read. The [SPARQL queries](https://www.w3.org/TR/shacl12-sparql/#sparql-functions) of the shapes graph can call the list parameter functions, through `rudof_rdf::rdf_impl::QueryFunctions`.

### Custom constraint components

The `constraint_components` module supports the [constraint components](https://www.w3.org/TR/shacl12-sparql/#sparql-constraint-components) that a shapes graph declares with `sh:ConstraintComponent`. The parser reads the declarations first. Then it makes a `RecordParser` of `rudof_rdf` for each component, and applies it to each shape with the parsers of the SHACL Core constraints. The validation needs the `sparql` feature.

### Order of a user interface

The `ui` module gives the order of the property shapes in a user interface, as [SHACL 1.2 UI](https://www.w3.org/TR/shacl12-ui/) defines it. It reads the shapes graph and does not draw the user interface:

- `ui::presentation_order` gives the property shapes of a node shape, with their property groups. It uses `sh:order`, `sh:group`, `shui:parentGroup` and `shui:defaultOrder`.
- `ui::role_precedence` gives the property shapes with a role, such as `shui:LabelRole`. The preferred one is the first.
- `ui::table_columns` gives the columns of a `shui:ValueTableViewer`.

## Documentation

See the [API reference](https://docs.rs/shacl) for all public types and functions.

## Internals

| Module | Content |
| --- | --- |
| `ast` | The abstract syntax of SHACL shapes. |
| `rdf` | Reads and writes shapes graphs as RDF. |
| `ir` | The compiled internal representation that the validator uses. |
| `validator` | The two engines, the validation report and the subgraph tracking. |
| `sparql_functions` | The SPARQL functions of node expressions: table, parser and evaluation. |
| `node_functions` | The custom functions of node expressions: declarations, calls and scope. |
| `constraint_components` | The custom constraint components: declarations, constraints and writer. |
| `rules` | Runs the inference rules of a shapes graph. |
| `visualizer` | Draws a shapes graph as a class diagram. |
| `ui` | The order of the property shapes in a user interface. |
| `types` | Shared types. |

The `visualizer` module draws the compiled shapes with the backends of [`rudof_viz`](https://crates.io/crates/rudof_viz). `VisualShaclSchema::to_diagram` makes one class box for each named shape and each shape with targets. The first compartment has the targets and the node constraints. The second compartment has a line for each property shape, such as `:name : xsd:string ?`. A `sh:node` reference is an arrow, and `sh:or`, `sh:and`, `sh:xone` and `sh:not` are small boxes, as in the diagrams of ShEx schemas. `ShaclVisualizationConfig` sets the styles of the boxes.

```sh
rudof shacl -s person_shapes.ttl -r svg -o person_shapes.svg
```

The tests use the [W3C SHACL test suite](https://w3c.github.io/data-shapes/data-shapes-test-suite/), which is a git submodule. Before you run the tests, run this command in the repository root:

```sh
git submodule update --init --recursive
```

The [`shacl_testsuite`](https://github.com/rudof-project/rudof/tree/master/shacl_testsuite) crate runs the full W3C manifests.

The [rudof test suite](https://github.com/rudof-project/rudof/tree/master/shacl/tests/rudof-test-suite) has more tests in the same manifest format, such as the reproductions of issues. `cargo test -p shacl --test shacl_testsuite` runs both suites.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

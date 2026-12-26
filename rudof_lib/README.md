# rudof_lib

[![crates.io](https://img.shields.io/crates/v/rudof_lib.svg)](https://crates.io/crates/rudof_lib)
[![docs.rs](https://img.shields.io/docsrs/rudof_lib)](https://docs.rs/rudof_lib)

The main library of rudof, a semantic-less tool for the Semantic Web. It gives one entry point, the `Rudof` struct, to all the rudof features:

- Load and serialize RDF data and property graph data.
- Load, check, serialize and validate ShEx schemas.
- Load, serialize and validate SHACL shapes.
- Load, serialize and validate PG-Schemas.
- Load, run and serialize SPARQL queries and their results.
- Convert and compare schemas.
- Load and serialize DCTAP profiles, rdf-config documents and SPARQL service descriptions.
- Generate synthetic data from schemas.

This crate is part of [rudof](https://github.com/rudof-project/rudof). The `rudof` command line tool, the Python package and the WebAssembly package all use it.

## Installation

```sh
cargo add rudof_lib
```

RDF data, ShEx, SHACL and SPARQL are always available. The other subsystems are optional, so that you can make smaller builds, for example for WebAssembly.

| Feature | Default | Description |
| --- | --- | --- |
| `sparql` | yes | SPARQL queries and endpoints. |
| `comparison` | yes | Schema comparison. |
| `conversion` | yes | Schema conversion between ShEx, SHACL, DCTAP, rdf-config and CoShaMo, from these languages to UML, HTML and SPARQL, and from SHACL targets to a ShapeMap, and UML and image output of ShEx schemas. |
| `dctap` | yes | DCTAP profiles. |
| `pg-db` | yes | The embedded property graph database (`lbug`, a C++ library). Native targets only. |
| `pgschema` | yes | PG-Schemas and property graph data. |
| `rdf-config` | yes | rdf-config documents. |
| `qlever` | no | The QLever backend, which runs in Docker. |
| `jspi` | no | Remote SPARQL endpoints on WebAssembly, through the JavaScript `fetch` function and JSPI. |
| `http-client` | no | Lets a `SERVICE` clause in a query or a SHACL-SPARQL constraint on in-memory data reach remote endpoints. Native targets only. |

## Usage

Each operation starts with a method call on a `Rudof` instance. The method returns a builder for the operation. You chain options on the builder, and then call `.execute()`.

```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{InputSpec, ShExFormat, ResultShExValidationFormat};
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());

let data = vec![InputSpec::from_str(r#"
    prefix : <http://example.org/>
    :alice :name "Alice" .
"#)?];
rudof.load_data().with_data(&data).execute()?;

let schema = InputSpec::from_str(r#"
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>
    :Person { :name xsd:string }
"#)?;
rudof.load_shex_schema(&schema).with_shex_schema_format(&ShExFormat::ShExC).execute()?;

let shapemap = InputSpec::from_str("<http://example.org/alice>@<http://example.org/Person>")?;
rudof.load_shapemap(&shapemap).execute()?;
rudof.validate_shex().execute()?;

rudof.serialize_shex_validation_results(&mut std::io::stdout())
    .with_result_shex_validation_format(&ResultShExValidationFormat::Compact)
    .execute()?;
```

The [Rust library section](https://rudof-project.github.io/rudof/library/rust.html) of the user manual has examples for every domain: data, ShEx, SHACL, property graphs, SPARQL, conversion and data generation.

## Documentation

- See the [API reference](https://docs.rs/rudof_lib) for all public types and functions.
- The [user manual](https://rudof-project.github.io/rudof/) describes the same operations through the `rudof` command line tool.

## Internals

The package structure keeps the public API small and stable, and the implementations modular and testable.

| Path | Content |
| --- | --- |
| `src/lib.rs` | The crate root. It re-exports `Rudof`, `RudofConfig`, the errors and the formats. |
| `src/rudof.rs` | The `Rudof` struct, which holds the state (loaded data, schemas, results). Its methods return builders, grouped by domain. |
| `src/config/` | `RudofConfig`: the configuration, its layered discovery and the logging configuration. |
| `src/api/` | One folder per domain (`data`, `shex`, `shacl` and more). Each folder has a trait that describes the operations, `builders/` with the public builder types, and `implementations/` with the code that runs each operation. |
| `src/formats/` | Enums for input and output formats, for example `ShExFormat`, `InputSpec` and `ConversionFormat`. |
| `src/types/` | Shared domain types, for example `Data` and `QueryResult`. |
| `src/errors/` | One error type per domain, and the top-level `RudofError` that combines them. |
| `src/display/` | Text rendering of results. |
| `src/utils/` | Internal helpers. |

### Staging internals

- A rollback costs the size of the staged changes, not the size of the graph. Each triple-level change is journaled with its exact inverse. A change that the graph did not make journals nothing.
- `load_data`, `dereference` and `reset_data` cannot be inverted triple by triple. Before they run, the frame takes a copy-on-write snapshot of the session data.
- The snapshot is cheap to take but not cheap to keep. The in-memory backend holds its graph behind an `Arc`, so `journal_snapshot` clones a handle. The first write that finds the handle shared copies the graph through `Arc::make_mut`. The cost is one copy of the graph per frame that takes a snapshot. A second `load_data` in the same frame finds the snapshot (`StagingFrame::has_snapshot`) and copies nothing. `reset_data` replaces the data, so it copies nothing and only keeps the old graph.
- Each nested frame takes its own snapshot. Two nested frames that both load data hold three versions of the graph at the same time.
- Every write to the data must be journaled. The journal helpers are in `api::data::staging`. If no frame is open, they do nothing. Call `journal_added` or `journal_removed` after a triple-level write, and `journal_snapshot` before a write that cannot be inverted. The raw accessor `utils::rdf_data_mut_unjournaled` has this name as a warning: a write through it without a journal call cannot be rolled back. `reset_all` is the only exception: it drops the open frames.

### Dependencies

The main internal dependencies are `rudof_rdf`, `rudof_rdf_sink`, `rudof_viz`, `rudof_config`, `shex_ast`, `shex_validation`, `shacl`, `sparql_service` and `rudof_generate`. The optional features add `dctap`, `pgschema`, `rdf_config`, `shapes_converter`, `shapes_comparator` and `lbug`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

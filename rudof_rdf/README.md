# rudof_rdf

[![crates.io](https://img.shields.io/crates/v/rudof_rdf.svg)](https://crates.io/crates/rudof_rdf)
[![docs.rs](https://img.shields.io/docsrs/rudof_rdf)](https://docs.rs/rudof_rdf)

The RDF foundation of rudof. It defines generic traits to read, query, build and visualize RDF graphs, and implementations for in-memory graphs, SPARQL endpoints and QLever.

This crate is part of [rudof](https://github.com/rudof-project/rudof). Most rudof crates depend on it.

## Installation

```sh
cargo add rudof_rdf
```

| Feature | Default | Description |
| --- | --- | --- |
| `sparql` | yes | SPARQL support and `OxigraphEndpoint`, the remote SPARQL client. Without it, `rudof_rdf` does not depend on `oxigraph`. |
| `http-client` | no | Lets a `SERVICE` clause in a query on `OxigraphInMemory` reach the endpoint that it names. Without it, such a query is refused. Native targets only. |
| `qlever` | no | The QLever backend (`QleverGraphContainer`). Native targets only. |
| `qlever-docker-tests` | no | Enables the QLever integration tests. Running them needs Docker. |
| `jspi` | no | Remote SPARQL endpoints on WebAssembly, through the JavaScript `fetch` function and JSPI. |

`http-client` is off by default, so that a program that links rudof does not make outbound requests that it did not ask for. Remote endpoints use `reqwest` and do not need it. `sparql_service`, `shacl` and `rudof_lib` pass the feature on with the same name. The `rudof` command line tool, `pyrudof`, `rudof_mcp` and the Emacs bindings turn it on.

## Usage

```rust
use rudof_iri::iri;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;

let mut graph = OxigraphInMemory::new();
graph.add_triple(
    iri!("http://example.org/alice"),
    iri!("http://example.org/knows"),
    iri!("http://example.org/bob"),
)?;
assert_eq!(graph.len(), 1);
```

`OxigraphInMemory` is an RDF dataset. The methods of the traits, such as `len` and `triples`, read its default graph. The named graphs of TriG, N-Quads and JSON-LD are also there, and SPARQL queries can use them:

```rust
use rudof_iri::iri;
use rudof_rdf::rdf_core::{RDFFormat, query::QueryRDF};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

let trig = "PREFIX : <http://example.org/> :autumn2024 { :alice :enrolledIn :math201 }";
let mut dataset = OxigraphInMemory::from_str(trig, &RDFFormat::TriG, None, &ReaderMode::Strict)?;
assert_eq!(dataset.len(), 0);

let graph = dataset.named_graph(&iri!("http://example.org/autumn2024").into()).unwrap();
assert_eq!(graph.len(), 1);

dataset.ensure_store()?;
assert!(dataset.query_ask("PREFIX : <http://example.org/> ASK { GRAPH ?g { :alice :enrolledIn :math201 } }")?);
```

The [low-level RDF page](https://rudof-project.github.io/rudof/library/rust/rdf.html) of the user manual describes the traits and the implementations, and has a parser combinator example.

## Documentation

See the [API reference](https://docs.rs/rudof_rdf) for all public types and functions.

## Internals

### Modules

`rdf_core` holds the generic RDF code:

| Module | Content |
| --- | --- |
| `rdf`, `neighs_rdf`, `build_rdf`, `focus_rdf`, `async_rdf` | The core traits. |
| `term` | RDF terms: IRIs, blank nodes, literals and triples. |
| `parser` | Parsers for RDF nodes and documents, including the parser combinators. |
| `query` | SPARQL queries and results. |
| `vocabs` | RDF, RDFS, XSD and SHACL vocabulary constants. |
| `shacl_path` | SHACL property paths. |
| `blank_node_mode` | `BlankNodeMode` (`Simplify` or `Preserve`). `BuildRDF::serialize_with_blank_node_mode` uses it to rename blank nodes to `_:b0`, `_:b1` and so on, or to keep their labels. |
| `visualizer` | `VisualRDFGraph`, which builds a diagram of an RDF graph with [`rudof_viz`](https://crates.io/crates/rudof_viz). |
| `matcher`, `neighs_iterator` | Graph navigation and matching. |
| `endpoint_description`, `endpoint_limits` | Endpoint metadata and request limits. |
| `rdf_data_config`, `rdf_format` | The RDF configuration and the RDF formats. |

`rdf_impl` holds the backends:

| Module | Content |
| --- | --- |
| `oxigraph` | `OxigraphInMemory` (an `oxrdf::Graph` for the default graph and for each named graph, plus an optional Oxigraph `Store` for SPARQL), `OxigraphEndpoint` (a remote endpoint client), and `oxrdf_impl`, the shared `oxrdf` implementations of the traits. |
| `qlever` | `QleverGraphContainer`, a local QLever Docker container. |
| `backend`, `endpoint_strategy` | Backend selection and endpoint access strategies. |

All backends implement the same traits: `Rdf`, `NeighsRDF`, `QueryRDF`, `FocusRDF`, `BuildRDF` and `AsyncRDF`. Code can change the backend without other changes.

`OxigraphEndpoint` reads with GET requests and keeps one HTTP client per `QueryResultFormat`. `update` sends a SPARQL Update with POST to `update_iri`, on native targets only.

### QLever backend

`QleverGraphContainer` runs a QLever Docker container and exposes it as another `Rdf` implementation. It produces the same `oxrdf` types as `OxigraphInMemory`. The data is in a QLever index on disk, and the backend queries it through the SPARQL endpoint of the container.

| File | Content |
| --- | --- |
| `config.rs` | `QleverConfig`, `InputFile` and `NativeFormat`. The configuration maps to the flags of the QLever index builder and server. |
| `cli_probe.rs` | Detects the QLever CLI version of the image (v1: `IndexBuilderMain`/`ServerMain`, v2: `qlever-index`/`qlever-server`), pings Docker and pulls the image. |
| `decompressor.rs` | The host-side decompressors: the `CompressionStrategy` trait, `Bzip2Strategy` and `XzStrategy`. |
| `index_builder.rs` | Builds the index on disk with one-shot containers. If the index exists, it skips the build. |
| `server.rs` | `QleverServer`, the long-running container, with the port mapping and the readiness probe. |
| `graph_container.rs` | `QleverGraphContainer`. It uses an `OxigraphEndpoint` that points at the container. |
| `error.rs` | `QleverError`. |

Design decisions:

- Indexing is idempotent. The index folder holds a `<name>.meta` file. `IndexHandle::is_built()` finds it and skips a new build.
- `from_paths(paths, format, config)` indexes any number of files in one pass. `from_path` and `from_reader` call it. An explicit format overrides the detection from the file extension.
- QLever reads only Turtle, N-Triples and N-Quads. The backend converts other formats with `oxrdfio` first: TriG and JSON-LD to N-Quads, and RDF/XML and N3 to N-Triples.
- Compressed dumps (for example `dump.nt.bz2` or `data.ttl.xz`) go to the container through stdin. The backend runs the decompressor on the host and streams its output. It attaches to the container before it starts it. It runs the stdin copy, the output drain and the stderr capture concurrently with `tokio::try_join!`. If the decompressor fails, the error is `QleverError::DecompressorExit`, with the end of its stderr output. A build accepts at most one compressed input.
- To add a compression format (for example gzip or zstd), add a `CompressionStrategy` implementation, a match arm in `Compression::strategy` and an entry in `strategies()`.
- The backend is read-only. `add_triple`, `remove_triple`, `add_type` and `add_bnode` return `QleverError::ReadOnly`.
- The trait methods are synchronous, but the work is async. `QleverGraphContainer` also has async constructors and async query methods (`query_select_async`, `query_construct_async`, `query_ask_async`).
- Clones share the container and the HTTP connection pool through an `Arc`. When the last clone is dropped, the container stops. If `auto_delete_if_created` is set and this run created the index, the index is deleted.

The `[rdf.qlever]` table of the rudof configuration file sets the `QleverConfig`.

### Dependencies

- rudof crates: `rudof_iri`, `prefixmap`, `rudof_viz` and `rudof_config`.
- External crates: `oxigraph`, `oxrdf`, `oxrdfio`, `oxttl`, `oxrdfxml`, `oxjsonld`, `oxiri`, `oxilangtag`, `oxsdatatypes`, `reqwest` and `tokio`. The `qlever` feature adds `testcontainers`, `bollard`, `nix`, `futures` and `tokio-util`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

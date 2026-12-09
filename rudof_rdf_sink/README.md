# rudof_rdf_sink

[![crates.io](https://img.shields.io/crates/v/rudof_rdf_sink.svg)](https://crates.io/crates/rudof_rdf_sink)
[![docs.rs](https://img.shields.io/docsrs/rudof_rdf_sink)](https://docs.rs/rudof_rdf_sink)

Destinations for the RDF triples that rudof produces. A producer, such as the data generator, a validation report or an RDF transformation, pushes triples into a sink. The caller selects the sink, and with it the destination of the triples.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_rdf_sink
```

| Feature | Default | Description |
| --- | --- | --- |
| `sparql-update` | no | Adds `SparqlUpdateSink` and `BuildRdfSink::upload_to`. Native targets only. |

## Usage

| Sink | What it does |
| --- | --- |
| `BuildRdfSink<B>` | Keeps the triples in a graph and gives the graph back. `GraphSink` is the in-memory version. |
| `CountingSink` | Counts the triples and discards them. It is the right sink for a graph that does not fit in memory. |
| `WriterSink<W>` | Writes the triples to a writer as N-Triples, N-Quads, Turtle or TriG. |
| `SparqlUpdateSink` | Sends the triples to a SPARQL endpoint in `INSERT DATA` batches. |

All sinks implement the `RdfSink` trait:

```rust
pub trait RdfSink {
    fn declare_prefix(&mut self, alias: &str, iri: &IriS) -> Result<(), RdfSinkError>;
    fn declare_prefixes(&mut self, prefixes: PrefixMap) -> Result<(), RdfSinkError>;
    fn declare_base(&mut self, base: &IriS) -> Result<(), RdfSinkError>;
    fn push(&mut self, triple: oxrdf::Triple) -> Result<(), RdfSinkError>;
    fn flush(&mut self) -> Result<(), RdfSinkError>;
    fn finish(&mut self) -> Result<SinkReport, RdfSinkError>;
    fn report(&self) -> SinkReport;
}
```

To share a sink with a producer that outlives the call, use `TriplesSink`, which is `Arc<Mutex<dyn RdfSink + Send>>`. Keep your own `Arc` to the concrete sink. After the producer is done, read the sink through it.

## Documentation

See the [API reference](https://docs.rs/rudof_rdf_sink) for all public types and functions.

## Internals

### flush and finish

`flush` sends all the triples pushed so far to the destination. `finish` tells the sink that no more triples come. It does the work of `flush`, then closes the sink and returns the report.

| | `flush` | `finish` |
| --- | --- | --- |
| Number of calls | Any | One |
| After the call | The sink takes more triples | `push` and `finish` fail with `Finished` |
| Returns | `()` | `SinkReport` |
| `BuildRdfSink` | Does nothing: the graph is the destination | Closes and reports |
| `CountingSink` | Does nothing: the sink holds no triples | Closes and reports |
| `WriterSink` | Flushes the writer | Flushes, closes and reports |
| `SparqlUpdateSink` | Sends the partial batch | Sends the last batch, closes and reports |

### Declarations

If the destination has no syntax for a declaration, the sink drops it and returns `Ok`.

| Case | Result |
| --- | --- |
| A prefix in `CountingSink`, `SparqlUpdateSink`, or an N-Triples or N-Quads `WriterSink` | `Ok`, dropped |
| A prefix or base in a Turtle or TriG `WriterSink`, before the first triple | `Ok`, written in the prelude |
| A prefix or base in a Turtle or TriG `WriterSink`, after the first triple | `Err(DeclaredTooLate { what })` |
| Any declaration after `finish` | `Err(Finished)` |

### SinkReport

`SinkReport { triples: u64 }` counts the pushed triples, duplicates included. A streaming sink cannot find duplicates without a copy of the graph, and the purpose of the sink is to avoid that copy. For more information about a kept graph, use the graph: `BuildRdfSink::graph()` returns the whole `BuildRDF`.

### BuildRdfSink

`BuildRdfSink<B: BuildRDF>` is the default sink. It covers the in-memory graph and the native API of a triple store. Its inherent methods are `new`, `graph`, `graph_mut`, `into_graph` and, with the `sparql-update` feature, `upload_to`. `upload_to` reads the graph into a `SparqlUpdateSink`. It does not consume the sink or the graph, and it works before and after `finish`.

### WriterSink

The default format is N-Triples. `with_format` also accepts N-Quads, Turtle and TriG. These four formats are the ones that `oxttl` can serialize incrementally. `with_format` refuses RDF/XML, JSON-LD and N3 with `NotStreamable`.

The Turtle and TriG serializer groups consecutive triples with `;` and `,` as they arrive. Because of this, the last statement stays open between pushes:

| Format | After `flush` | After `finish` |
| --- | --- | --- |
| N-Triples, N-Quads | A complete document | A complete document |
| Turtle, TriG | The document ends in the middle of a statement | A complete document |

The prelude, with the prefixes and the base, is written with the first triple. A declaration after the first triple fails with `DeclaredTooLate`.

### SparqlUpdateSink

`push` adds the triple to a batch. If the batch is full, the sink sends it. `flush` sends a partial batch, and `finish` sends the last one. Each request is an `INSERT DATA` with the triples in N-Triples syntax and absolute IRIs.

- Batches split the scope of blank nodes. Each `INSERT DATA` creates new blank nodes, so a blank node in two batches becomes two nodes in the store. To keep a structure in one scope, use `with_batch_size(usize::MAX)`, or use a large batch size and call `flush` at the boundaries of the producer.
- RDF 1.2 triple terms are written `<<( ... )>>`. A SPARQL 1.1 endpoint rejects them.

### Producers

- ShEx validation: `ValidatorConfig::with_read_sink` receives every triple that the validator reads. `with_valid_sink` and `with_invalid_sink` receive the valid and invalid subgraphs. The `--statistics`, `--visited`, `--valid` and `--invalid` options of `rudof shex-validate` use these sinks.
- SHACL validation: `ShaclConfig::with_read_sink`, `with_valid_sink` and `with_invalid_sink` do the same. The processor reads the data through a `ReadRecorder` store, and a `SubgraphTracker` assigns each read to the focus node and shape under validation. This works with the native engine only.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

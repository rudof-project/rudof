# sparql_service

[![crates.io](https://img.shields.io/crates/v/sparql_service.svg)](https://crates.io/crates/sparql_service)
[![docs.rs](https://img.shields.io/docsrs/sparql_service)](https://docs.rs/sparql_service)

Support for [SPARQL Service Descriptions](https://www.w3.org/TR/sparql12-service-description/), and a SPARQL query processor for RDF data in memory or on endpoints. The query engine is [Oxigraph](https://github.com/oxigraph/oxigraph).

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add sparql_service
```

| Feature | Default | Description |
| --- | --- | --- |
| `sparql` | yes | The SPARQL query processor. |
| `qlever` | no | The QLever backend. |
| `jspi` | no | Remote SPARQL endpoints on WebAssembly. |
| `http-client` | no | Lets a `SERVICE` clause in a query on in-memory data reach remote endpoints. Native targets only. |

## Usage

| Item | Purpose |
| --- | --- |
| `ServiceDescription` | A SPARQL service description: endpoint, features, datasets, graphs and partitions. |
| `ServiceDescriptionParser` | Reads a service description from RDF. |
| `ServiceDescriptionFormat` | The output format of a service description. |
| `query_processor` | Runs SPARQL queries. |
| `srdf_data` | RDF data from files, endpoints or both, as one queryable source. |

The `rudof service` and `rudof query` commands use this crate. The [service page](https://rudof-project.github.io/rudof/cli_usage/service.html) of the user manual has examples.

## Documentation

See the [API reference](https://docs.rs/sparql_service) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

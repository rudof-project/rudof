# mie

[![crates.io](https://img.shields.io/crates/v/mie.svg)](https://crates.io/crates/mie)
[![docs.rs](https://img.shields.io/docsrs/mie)](https://docs.rs/mie)

An implementation of MIE (Metadata Interoperability Exchange). MIE is a YAML format that describes an RDF dataset: its schema as shape expressions, example data, SPARQL queries and cross references. The main use of MIE is to give MCP (Model Context Protocol) servers a description of a SPARQL endpoint.

MIE was developed at the [DBCLS BioHackathon 2025](https://2025.biohackathon.org/).

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add mie
```

## Usage

The `Mie` type holds a MIE document and serializes it as YAML. The `shapes_converter` crate creates MIE documents from SPARQL service descriptions, and the `rudof service` command exposes this conversion. The [service page](https://rudof-project.github.io/rudof/cli_usage/service.html) of the user manual has examples.

## Documentation

See the [API reference](https://docs.rs/mie) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

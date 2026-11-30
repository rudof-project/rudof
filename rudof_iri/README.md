# rudof_iri

[![crates.io](https://img.shields.io/crates/v/rudof_iri.svg)](https://crates.io/crates/rudof_iri)
[![docs.rs](https://img.shields.io/docsrs/rudof_iri)](https://docs.rs/rudof_iri)

A small wrapper for IRIs (Internationalized Resource Identifiers). It gives rudof one simple IRI interface, so that the underlying implementation can change without changes to the code that uses it.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_iri
```

## Usage

Create an IRI, optionally against a base IRI, and extend it:

```rust
use rudof_iri::IriS;

let base = IriS::from_str_base("https://example.org/", None)?;
let course = base.extend("course")?;
assert_eq!(course.as_str(), "https://example.org/course");
```

The `iri!` macro creates an `IriS` from a string literal:

```rust
use rudof_iri::{iri, IriS};

let person: IriS = iri!("https://schema.org/Person");
```

Main types:

| Item | Purpose |
| --- | --- |
| `IriS` | An absolute IRI. |
| `Iri` | The trait that IRI implementations share. |
| `iri!`, `iri_once!` | Macros that create IRIs from strings. |
| `Dereferencer`, `set_dereferencer` | Download the content behind an IRI. |
| `IriRegistry` | Interns IRIs so that equal IRIs share memory. |

## Documentation

See the [API reference](https://docs.rs/rudof_iri) for all public types and functions.

## Internals

The crate uses the `oxiri` and `oxrdf` crates.

All rudof crates that handle IRIs depend on it, for example `prefixmap`, `rudof_rdf`, `shex_ast`, `shacl`, `dctap` and `sparql_service`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

# prefixmap

[![crates.io](https://img.shields.io/crates/v/prefixmap.svg)](https://crates.io/crates/prefixmap)
[![docs.rs](https://img.shields.io/docsrs/prefixmap)](https://docs.rs/prefixmap)

An implementation of RDF prefix maps. A prefix map is a list of aliases for IRIs, as Turtle, SPARQL and ShEx use them:

```turtle
prefix schema: <https://schema.org/>
prefix :       <https://example.org/>
```

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add prefixmap rudof_iri
```

## Usage

Create a prefix map, then resolve qualified names and qualify IRIs:

```rust
use std::str::FromStr;
use prefixmap::PrefixMap;
use rudof_iri::IriS;

let mut pm = PrefixMap::new();
pm.add_prefix("schema", IriS::from_str("https://schema.org/")?);
pm.add_prefix("", IriS::from_str("https://example.org/")?);

// "schema:knows" -> <https://schema.org/knows>
let knows = pm.resolve("schema:knows")?;

// <https://schema.org/Person> -> "schema:Person"
let person = IriS::from_str("https://schema.org/Person")?;
assert_eq!(pm.qualify(&person), "schema:Person");
```

The crate also includes two predefined prefix maps:

- `PrefixMap::basic()`: common prefixes: `rdf`, `rdfs`, `xsd`, `sh`, `dc` and the default prefix `:` for `http://example.org/`.
- `PrefixMap::wikidata()`: the [Wikidata prefixes](https://www.mediawiki.org/wiki/Wikibase/Indexing/RDF_Dump_Format#Full_list_of_prefixes).

## Documentation

See the [API reference](https://docs.rs/prefixmap) for all public types and functions.

## Internals

The map keeps the insertion order of the aliases. It uses the `indexmap` and `rudof_iri` crates.

Most rudof crates that read or write RDF use it, for example `rudof_rdf`, `shex_ast`, `shacl` and `shapes_converter`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

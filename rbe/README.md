# rbe

[![crates.io](https://img.shields.io/crates/v/rbe.svg)](https://crates.io/crates/rbe)
[![docs.rs](https://img.shields.io/docsrs/rbe)](https://docs.rs/rbe)

An implementation of Regular Bag Expressions (RBE) in Rust. A regular bag expression is like a regular expression, but it matches an unordered bag of symbols instead of a sequence. The rudof ShEx validator uses RBE to match the triples of a node against the triple expressions of a shape.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rbe
```

## Usage

Most users do not use this crate directly. The [`shex_validation`](https://crates.io/crates/shex_validation) crate uses it.

| Item | Purpose |
| --- | --- |
| `Rbe` | A regular bag expression. |
| `Bag` | A bag (multiset) of symbols. |
| `Cardinality`, `Min`, `Max` | Repetition bounds. |
| `RbeTable` | Matches a bag of values against an expression with conditions. |
| `feasibility` | The feasibility layer that ShEx `EXTENDS` uses. |

## Documentation

See the [API reference](https://docs.rs/rbe) for all public types and functions.

Background papers:

- S. Staworko, I. Boneva, J. E. Labra Gayo, S. Hym, E. Prud'hommeaux, H. Solbrig. [Complexity and Expressiveness of ShEx for RDF](https://labra.weso.es/publication/2015_complexityexpressivenessshexrdf/). ICDT 2015.
- I. Boneva, J. E. Labra Gayo, E. Prud'hommeaux. [Semantics and Validation of Shapes Schemas for RDF](https://doi.org/10.1007/978-3-319-68288-4_7). ISWC 2017.

An earlier implementation in Scala is part of [SHEX-s](https://www.weso.es/shex-s/docs/rbe).

## Internals

The matcher computes derivatives of the expression for each symbol of the bag. The feasibility layer is described in the [feasibility model](https://github.com/rudof-project/rudof/blob/master/dev-docs/shex/feasibility-model.md) design document.

Run the benchmark with:

```sh
cargo bench -p rbe --bench match_bag
```

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

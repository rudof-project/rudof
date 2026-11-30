# rudof_earl

[![crates.io](https://img.shields.io/crates/v/rudof_earl.svg)](https://crates.io/crates/rudof_earl)
[![docs.rs](https://img.shields.io/docsrs/rudof_earl)](https://docs.rs/rudof_earl)

[EARL 1.0](https://www.w3.org/TR/EARL10-Schema/) (Evaluation and Report Language) reports, built in memory and serialized as RDF.

The W3C uses EARL to collect implementation reports. A report has one `earl:Assertion` per test. The assertion says what was tested, against which criterion, and with what outcome. For example, the [SHACL implementation report](https://w3c.github.io/data-shapes/data-shapes-test-suite/) is built from EARL files.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_earl
```

## Usage

Build an `EarlReport` with one `Assertion` per test, then serialize it as RDF. The main types are:

| Type | EARL term |
| --- | --- |
| `EarlReport` | The report document: its metadata, the software and the assertions. |
| `Assertion` | `earl:Assertion`: subject, test, result and assertor. |
| `TestResult` | `earl:TestResult`: outcome, mode, information, pointer and date. |
| `Software`, `Release` | `doap:Project`, `earl:Software` and `doap:Version`. |
| `Assertor` | `earl:Assertor`, with an optional description. |
| `Outcome` | `Passed`, `Failed`, `CantTell`, `Inapplicable` or `Untested`. |
| `TestMode` | `Automatic`, `Manual`, `SemiAuto`, `Undisclosed` or `UnknownMode`. |

The `shacl_testsuite` crate in the rudof repository uses this crate to write the rudof SHACL report.

## Documentation

See the [API reference](https://docs.rs/rudof_earl) for all public types and functions.

## Internals

- `TestResult` and `Assertion` have an `extra: Vec<(IriS, Object)>` field. It adds domain-specific triples to the node, so the crate needs no dependency on a test domain.
- The document metadata (`dct:issued`, `dct:title`, `foaf:maker`, `foaf:primaryTopic`) needs a subject. The crate writes it only after you name the document with `EarlReport::with_document`. Pass the IRI where you publish the report. The Turtle `<>` is a relative IRI, and a graph cannot hold it.
- The crate depends on `rudof_rdf`, `rudof_iri` and `prefixmap`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

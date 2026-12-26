# dctap

[![crates.io](https://img.shields.io/crates/v/dctap.svg)](https://crates.io/crates/dctap)
[![docs.rs](https://img.shields.io/docsrs/dctap)](https://docs.rs/dctap)

A processor for [DCTAP](https://www.dublincore.org/specifications/dctap/) (Dublin Core Tabular Application Profiles). DCTAP describes a data model as a table of shapes and statements, in a CSV or spreadsheet file. This crate reads DCTAP files from CSV and Excel, and writes CSV.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add dctap
```

## Usage

Read a DCTAP CSV file and list its shapes:

```rust
use dctap::{dctap::DCTap, tap_config::TapConfig};

let config = TapConfig::default();
let tap = DCTap::from_path("examples/dctap/book.csv", &config)?;
for shape in tap.shapes() {
    println!("{:?}", shape.shape_label());
}
```

`DCTap::write_csv` writes a profile as CSV, with the 12 columns of DCTAP.

To read an Excel file, use `DCTap::from_excel(path, sheet_name, &config)`. `TapConfig` holds the reader configuration, for example the delimiter and the placeholder rules.

Main types:

| Type | Purpose |
| --- | --- |
| `DCTap` | A DCTAP profile: a list of shapes. |
| `TapShape`, `TapStatement` | One shape and one statement (row) of the profile. |
| `TapReader`, `TapReaderBuilder` | Lower-level readers that also report warnings. |
| `TapConfig` | The reader configuration. |
| `DCTAPFormat` | The input format: CSV or Excel. |
| `PlaceholderResolver` | Replaces placeholders in the profile values. |

The `rudof dctap` command uses this crate, and `rudof convert` converts DCTAP profiles to ShEx. The [dctap page](https://rudof-project.github.io/rudof/cli_usage/dctap.html) of the user manual has examples.

## Documentation

See the [API reference](https://docs.rs/dctap) for all public types and functions.

## Internals

The crate uses the `csv` crate for CSV files and the `calamine` crate for Excel files. It depends on `rudof_iri` and `prefixmap`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

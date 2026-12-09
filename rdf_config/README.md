# rdf_config

[![crates.io](https://img.shields.io/crates/v/rdf_config.svg)](https://crates.io/crates/rdf_config)
[![docs.rs](https://img.shields.io/docsrs/rdf_config)](https://docs.rs/rdf_config)

Support for [rdf-config](https://github.com/dbcls/rdf-config) documents. rdf-config, from DBCLS, describes the structure of an RDF dataset in YAML files. This crate reads and serializes those documents.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rdf_config
```

## Usage

```rust
use rdf_config::RdfConfigModel;

let model = RdfConfigModel::from_path("model.yaml")?;
let yaml = model.yaml();
```

| Type | Purpose |
| --- | --- |
| `RdfConfigModel` | An rdf-config document. It wraps a `yaml_rust2::Yaml` value. Use `from_path` or `from_reader` to read it, and `serialize` to write it. |
| `RdfConfigFormat` | The output format of `serialize`. |
| `RdfConfigError` | The error type. |

The `rudof rdf-config` command uses this crate. The [rdf-config page](https://rudof-project.github.io/rudof/cli_usage/rdf-config.html) of the user manual has examples.

## Documentation

See the [API reference](https://docs.rs/rdf_config) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

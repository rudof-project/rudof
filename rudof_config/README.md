# rudof_config

[![crates.io](https://img.shields.io/crates/v/rudof_config.svg)](https://crates.io/crates/rudof_config)
[![docs.rs](https://img.shields.io/docsrs/rudof_config)](https://docs.rs/rudof_config)

The shared TOML configuration layer of rudof. It parses, reads and writes configuration files, checks their version, and finds them on disk.

This crate is part of [rudof](https://github.com/rudof-project/rudof). Users configure rudof with a `rudof.toml` file. The [configuration page](https://rudof-project.github.io/rudof/general/configuration.html) of the user manual describes it.

## Installation

```sh
cargo add rudof_config
```

## Usage

Implement the `TomlConfig` trait for a configuration type to get the read and write functions:

```rust
use rudof_config::TomlConfig;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
struct MyConfig {
    name: Option<String>,
}

impl TomlConfig for MyConfig {}

let config = MyConfig::from_toml_str("name = \"example\"")?;
let text = config.to_toml_string()?;
```

| Item | Purpose |
| --- | --- |
| `TomlConfig` | `from_toml_str`, `from_path` and `to_toml_string` for a configuration type. |
| `ConfigError` | The error type. `IncompatibleVersion` tells that a file is for another rudof version. |
| `find_config_files_from` | Finds configuration files in a folder and its parent folders. |
| `user_config_file`, `system_config_file` | The paths of the user and system configuration files. |
| `read_toml_table`, `merge_tables` | Read TOML tables and merge one table into another. |

The file discovery functions are not available on WebAssembly.

## Documentation

See the [API reference](https://docs.rs/rudof_config) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

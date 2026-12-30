# Configuration

You can change the behavior of rudof with command line options or with a configuration file. Configuration files use [TOML syntax](https://toml.io/).

This page tells how rudof loads and merges the configuration. The [configuration reference](../references/config.md) lists all the keys, with their types and defaults.

## Where configuration comes from

rudof merges several sources. A later source in this list has priority over the earlier ones:

1. Built-in defaults. Every key has a default, so a configuration file needs only the keys that you want to change.
2. The system configuration file: a `config.toml` for the whole system, in the configuration folder of the platform:
   - Linux: `/etc/rudof/config.toml`
   - Windows: `%ProgramData%\rudof\config.toml`
   - macOS: `/etc/rudof/config.toml`
3. The user configuration file: a `config.toml` for each user in the configuration folder of the platform:
   - Linux: `~/.config/rudof/config.toml`
   - Windows: `%LOCALAPPDATA%\rudof\config.toml`
   - macOS: `~/Library/Application Support/rudof/config.toml`
4. Project `rudof.toml` files. rudof starts in the current working directory, goes up to the root of the file system, and merges every `rudof.toml` that it finds.
5. CLI options. Options on the command line always have priority.

rudof merges sources 1 to 3 key by key ("deep merge"). A file overrides only the keys that it sets. It gets all other keys from the layers below it.

### Use only one file

With `--config-file` (`-c`), rudof uses only that file and the built-in defaults. It does not look for other configuration files.

## Inspecting the effective configuration

The [`config`](../cli_usage/config.md) command shows the result of the merge as TOML:

```sh
rudof config                 # print to stdout
rudof config -o rudof.toml   # write to a file (a good starting template)
```

## Config file format

The configuration is a set of TOML tables, one per subsystem. A minimal example:

```toml
# Common settings live at the top level.
base_iri = "http://example.org/"
auto_base = false

# RDF data
[rdf]
base_iri = "http://example.org/"

# ShEx schema handling.
[shex]
show_imports = true

# ShEx validation
[shex_validator]
max_steps = 100
check_negation = true

# Diagnostic output (progress, retries, warnings). See "Logging" below.
[logging]
level = "info"

# Other tables: [shacl], [shacl2shex], [tap], [tap2shex], [shex2uml], [shex2html],
# [shex2sparql], [service], [comparator], [pg], [viz].
```

The [configuration reference](../references/config.md) lists the keys of each table.

A `base_iri` in a section (for example in `[rdf]`) overrides the top-level `base_iri` for that section only. Sections without their own `base_iri` use the top-level one. rudof copies shared sections, such as `[rdf]`, `[shex]` and `[tap]`, into the subsystems that use them (validation, conversion, SHACL). So you configure them once.

## Logging

`[logging].level` sets the detail of the diagnostic output of rudof: progress, retries and warnings. Command results go to stdout or `--output-file`, not to this output. The value is a [`tracing_subscriber::EnvFilter`](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html) string, usually a bare level: `"error"`, `"warn"`, `"info"`, `"debug"` or `"trace"`.

A bare level applies only to the rudof crates. Dependencies, such as the HTTP and TLS libraries and the line editor of the shell, stay at `warn`, so `debug` and `trace` show only rudof messages. To see the logs of a dependency too, write a filter with `=` or `,`, for example `"debug,reqwest=trace"`.

The `RUST_LOG` environment variable has priority over `[logging].level`. If both are unset, the level is `"info"`. rudof reads `RUST_LOG` only at startup. In the [shell](../cli_usage/shell.md), `config set logging.level <LEVEL>` changes the level for the rest of the session. See the [configuration reference](../references/config.md#logging--diagnostic-output).

## Load a configuration from Rust

Each configuration struct of rudof implements the `TomlConfig` trait of the [`rudof_config`](https://crates.io/crates/rudof_config) crate:

- `from_toml_str(&str)`: parse from a TOML string.
- `from_path(path)`: load from a TOML file.
- `to_toml_string()`: serialize to TOML.

[`RudofConfig`](https://docs.rs/rudof_lib/latest/rudof_lib/struct.RudofConfig.html) has the configuration of all the subsystems. Its `discover()` function merges the sources in the same order as the command line tool.

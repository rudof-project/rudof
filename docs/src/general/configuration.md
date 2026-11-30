# Configuration

Most commands can be customized either by passing parameters at run-time or through a
configuration file. Config files use [TOML syntax](https://toml.io/).

For a complete, field-by-field listing of every setting (with types and defaults), see the
[Config reference](../references/config.md). This page only covers how configuration is
loaded, merged, and structured.

## Where configuration comes from

rudof builds its effective configuration by layering several sources. From lowest to
highest precedence:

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

### An explicit --config-file skips the discovery

Passing an explicit file with `--config-file` / `-c` flag makes the tool use only that configuration file.
There is no discovery when the flag is present.

## Inspecting the effective configuration

To see exactly what rudof resolved from all of the above, use the `config` command, which
dumps the effective configuration as TOML:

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

# Diagnostic output (progress, retries, warnings) — see "Logging" below.
[logging]
level = "info"

# Other subsystems: [shacl], [tap], [tap2shex], [shex2uml], [shex2html],
# [shex2sparql], [service], [comparator].
```

See the [Config reference](../references/config.md) for every key each of these tables
accepts.

A `base_iri` in a section (for example in `[rdf]`) overrides the top-level `base_iri` for that section only. Sections without their own `base_iri` use the top-level one. rudof copies shared sections, such as `[rdf]`, `[shex]` and `[tap]`, into the subsystems that use them (validation, conversion, SHACL). So you configure them once.

> You can generate a starting template with `rudof config -o rudof.toml` and then edit it to your needs.

## Logging

`[logging].level` sets the detail of the diagnostic output of rudof: progress, retries and warnings. Command results go to stdout or `--output-file`, not to this output. The value is a [`tracing_subscriber::EnvFilter`](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html) string, usually a bare level: `"error"`, `"warn"`, `"info"`, `"debug"` or `"trace"`.

A bare level applies only to the rudof crates. Dependencies, such as the HTTP and TLS libraries and the line editor of the shell, stay at `warn`, so `debug` and `trace` show only rudof messages. To see the logs of a dependency too, write a filter with `=` or `,`, for example `"debug,reqwest=trace"`.

If unset, rudof uses the `$RUST_LOG` environment variable, and `"info"` if that is also unset. rudof reads `$RUST_LOG` only at startup. In the [shell](../cli_usage/shell.md), `config set logging.level <LEVEL>` changes the level for the rest of the session. See the [configuration reference](../references/config.md#logging--diagnostic-output).

## Loading configs programmatically

Every configuration struct in rudof implements the `TomlConfig` trait from the
[`rudof_config`](https://github.com/rudof-project/rudof/tree/master/rudof_config) crate,
which provides a uniform API:

- `from_toml_str(&str)`: parse from a TOML string.
- `from_path(path)`: load from a TOML file.
- `to_toml_string()`: serialize to TOML.

The aggregate [`RudofConfig`](https://github.com/rudof-project/rudof/blob/master/rudof_lib/src/config/rudof.rs)
additionally offers `discover()`, which implements the layered precedence described above.

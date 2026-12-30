# Troubleshooting and logging

## See what rudof does

rudof writes diagnostic messages (progress, retries, warnings) to stderr. Command results always go to stdout or to the `--output-file`. You can set the level of detail in three ways.

### The RUST_LOG environment variable

Set `RUST_LOG` to `error`, `warn`, `info`, `debug` or `trace`:

```sh
export RUST_LOG=debug                # bash, zsh
$env:RUST_LOG = "debug"              # PowerShell
$env.RUST_LOG = 'debug'              # nushell
```

A single level applies to the rudof crates only. Other libraries (HTTP, TLS, the shell line editor) stay at `warn`, so `debug` and `trace` show only rudof messages.

For more control, write a filter with `=` or `,`. rudof uses it as written. For example, this filter shows rudof at `info`, and the SHACL validator and the HTTP library at `trace`:

```sh
export RUST_LOG=info,shacl=trace,hyper=trace
```

The filter syntax is the one of [`tracing_subscriber::EnvFilter`](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html).

### The configuration file

To keep a level, set it in `rudof.toml`:

```toml
[logging]
level = "debug"
```

If `RUST_LOG` is set, it has priority over this value. See the [configuration reference](../references/config.md#logging--diagnostic-output).

### The interactive shell

Inside [`rudof shell`](../cli_usage/shell.md), change the level for the rest of the session:

```text
rudof> config set logging.level debug
```

rudof reads `RUST_LOG` only at startup. In the shell, use this command instead.

## Common problems

### The output has strange characters

rudof uses colors and box-drawing characters in tables. If your terminal does not show them correctly, set the `NO_COLOR` environment variable to turn off most colors. Output written with `--output-file` has no colors. Many commands also have a result format without tables, for example `-r json`.

### A relative IRI is an error

RDF data with relative IRIs needs a base IRI. Pass one with the `--base` option of the command, or set `base_iri` in the [configuration file](./configuration.md).

### A bare IRI is not recognized

In lax mode (the default), rudof recognizes a bare node argument as an IRI only when it contains `://`. For other IRIs, such as `urn:` or `mailto:` IRIs, write them in angle brackets: `<urn:isbn:0451450523>`. See [IRI normalization](../guides/iri-normalization.md).

### A prefixed name is not recognized

rudof resolves a prefixed name such as `:alice` with the prefixes of the data. If the data has no prefixes, write the full IRI: `"<http://example.org/alice>"`. In DCTAP profiles, the prefixes come from the [configuration file](../cli_usage/convert.md#configuration-files).

### The diagram needs PlantUML

The error `Required external resource not found at plantuml.jar` means that rudof does not find PlantUML. Set the `PLANTUML` environment variable to the path of the JAR file. You can also use Graphviz (`--viz-engine graphviz`) or the interactive `html` format. See [Prerequisites](../cli_usage/convert.md#prerequisites).

### A remote endpoint is slow or rejects requests

Public endpoints limit the request rate. Use `--min-request-interval`, `--max-concurrent-requests` and `--max-nodes-per-query` to reduce the load. See [RDF backends](../guides/backends.md).

### The build from source fails on Windows

Build inside WSL (Windows Subsystem for Linux), or use a [release binary](./installation.md#release-binaries).

## Get help

Ask questions in [GitHub Discussions](https://github.com/rudof-project/rudof/discussions). To report a bug, open an [issue](https://github.com/rudof-project/rudof/issues) with the command, the input files and the output with `RUST_LOG=debug`.

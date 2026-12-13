# CLI reference

The `rudof` command line tool has one subcommand per task:

```sh
rudof [OPTIONS] <COMMAND> [ARGS]
```

Run `rudof --help` for the list of commands, and `rudof <command> --help` for the options of one command.

## Global options

| Option | Description |
| --- | --- |
| `-d`, `--debug` | Increase the logging verbosity. Repeat it for more detail (`-dd`). |
| `-h`, `--help` | Print the help. |
| `-V`, `--version` | Print the version. |

## Common command options

Most commands accept these options:

| Option | Description |
| --- | --- |
| `-c`, `--config-file <FILE>` | A [configuration file](../general/configuration.md). |
| `-o`, `--output-file <FILE>` | Write the result to a file instead of the terminal. |
| `--force-overwrite` | Overwrite the output file if it exists. |
| `-r`, `--result-format <FORMAT>` | The format of the result. The values depend on the command. |
| `--backend <BACKEND>`, `-e`, `--endpoint <URL_OR_NAME>` | Where the RDF data is: in memory (default), QLever or a SPARQL endpoint. See [RDF backends](../guides/backends.md). |

Input arguments accept a file path, a URL, or `-` for stdin.

## Commands

### Session and setup

| Command | Description |
| --- | --- |
| [`config`](./config.md) | Show the configuration that rudof uses, as TOML. |
| [`shell`](./shell.md) | Start an interactive session. |
| [`mcp`](./mcp.md) | Start rudof as an MCP (Model Context Protocol) server. |

### RDF data and queries

| Command | Description |
| --- | --- |
| [`data`](./data.md) | Show information about RDF data, convert it, or draw it. |
| [`node`](./node.md) | Show the neighborhood of a node in an RDF graph. |
| [`query`](./query.md) | Run a SPARQL query. |
| [`sparql`](./sparql.md) | Show information about a SPARQL query. |
| [`infer`](./infer.md) | Infer RDF triples from data with SPARQL 1.2 RL rules or SHACL 1.2 inference rules. |
| [`service`](./service.md) | Show the description of a SPARQL service. |

### ShEx

| Command | Description |
| --- | --- |
| [`shex`](./shex.md) | Show information about a ShEx schema. |
| [`shex-check`](./shex_check.md) | Make sure that a ShEx schema is well-formed. |
| [`shex-path`](./shex_path.md) | Select elements of a ShEx schema with a ShExPath. |
| [`shapemap`](./shapemap.md) | Show information about a ShapeMap. |
| [`shex-validate`](./shex_validate.md) | Validate RDF data with a ShEx schema. |
| [`materialize`](./materialize.md) | Build an RDF graph from a ShEx schema with Map semantic actions. |

### SHACL

| Command | Description |
| --- | --- |
| [`shacl`](./shacl.md) | Show information about SHACL shapes. |
| [`shacl-validate`](./shacl_validate.md) | Validate RDF data with SHACL shapes. |
| [`validate`](./validate.md) | Validate RDF data with ShEx or SHACL. |

### Property graphs

| Command | Description |
| --- | --- |
| [`pgschema`](./pgschema.md) | Show information about a PG-Schema. |
| [`pgschema-validate`](./pgschema_validate.md) | Validate property graph data with a PG-Schema. |
| [`connect`](./connect.md) | Connect to (or create) a LadybugDB property graph database. |
| [`load`](./load.md) | Load RDF data into a LadybugDB database. |
| [`ddl`](./ddl.md) | Generate property graph DDL (Cypher or GQL) from RDF data. |

### Schemas and data models

| Command | Description |
| --- | --- |
| [`convert`](./convert.md) | Convert between data modeling languages, or to UML, HTML and SPARQL. |
| [`compare`](./compare.md) | Compare two schemas, or two RDF graphs. |
| [`dctap`](./dctap.md) | Show information about a DCTAP profile. |
| [`rdf-config`](./rdf-config.md) | Show information about an rdf-config document. |
| [`generate`](./generate.md) | Generate synthetic data from ShEx, SHACL or PG-Schema schemas. |

## Shell completions

`rudof-completions` generates completion scripts for bash, zsh, fish, PowerShell and other shells. See [Shell completions](../general/completion.md).

# rudof config

`rudof config` prints the effective configuration as TOML. It merges the built-in defaults, the user configuration file, and each `rudof.toml` between the root of the file system and the current folder. With `--config-file`, it uses only that file. See [Configuration](../general/configuration.md) for how rudof merges these sources.

The start of the output is similar to this:

```sh
$ rudof config
version = "0.3.55"
auto_base = false

[logging]
level = ""

[rdf]
local_base = true
pretty_json = true
colorize_json = false
html_extraction = "any"

[rdf.endpoints.UniProt]
name = "UniProt"
query_url = "https://sparql.uniprot.org/sparql"
min_request_interval_ms = 1100
...
```

The `[rdf.endpoints.*]` tables are the SPARQL endpoints with a name. You can use a name as the value of `--endpoint`, for example `--endpoint uniprot`. The name is not case sensitive. See the [default endpoints](../references/config.md#rdfendpointsname).

This output has only values, with no explanations. The [configuration reference](../references/config.md) gives the meaning, type and default of each key.

## Show one configuration file

For example, the file `my-rudof.toml` has these lines:

```toml
base_iri = "http://example.org/"

[shex_validator]
max_steps = 100
```

This command shows the defaults with the changes of that file only:

```sh
rudof config -c my-rudof.toml
```

## Write a configuration file

`rudof config -o rudof.toml` writes the configuration to a file. Then you can edit it.

## Options

```text
$ rudof config --help
Dump the effective configuration rudof is using as TOML

Usage: rudof config [OPTIONS]

Options:
  -c, --config-file <FILE>  Config file name
  -o, --output-file <FILE>  Output file name, default = terminal
      --force-overwrite     Force overwrite to output file if it already exists
  -h, --help                Print help
```

## See also

- [Configuration](../general/configuration.md): where rudof looks for the configuration files.
- [Configuration reference](../references/config.md): all the keys.

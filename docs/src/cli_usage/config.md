# rudof config

`rudof config` prints the effective configuration as TOML. It merges the built-in defaults, the user configuration file, and each `rudof.toml` between the root of the file system and the current folder. With `--config-file`, it uses only that file. See [Configuration](../general/configuration.md) for how rudof merges these sources.

```sh
rudof config
```

```toml
version = "0.3.9"
auto_base = false

[rdf]
local_base = true

[rdf.endpoints.Wikidata]
name = "Wikidata"
query_url = "https://query.wikidata.org/sparql"
# ...
```

`[rdf.endpoints.*]` lists the SPARQL endpoints registered by name, the ones usable as `--endpoint wikidata` or `--backend endpoint=wikidata` (matched case-insensitively, so `wikidata`/`Wikidata`/`WikiData` are all the same endpoint). `Wikidata`, `DBpedia` and `UniProt` are registered by default.

This output has only values, with no explanations. The [configuration reference](../references/config.md) gives the meaning, type and default of each key.

## Inspecting a specific config file
```sh
rudof config -c my-rudof.toml
```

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

# rudof shell

`rudof shell` starts an interactive session. Each line is a rudof command, without the word `rudof`. The data and the schemas stay loaded, so the next commands can use them.

## Starting
```sh
rudof shell
```

```
                 _        ___
                | |      / __)
  ____ _   _  _ | | ___ | |__
 / ___) | | |/ || |/ _ \|  __)
| |   | |_| ( (_| | |_| | |
|_|    \____|\____|\___/|_|
Type 'help' for available commands, 'exit' to quit.
rudof>
```

## Running commands
The commands have the same syntax as on the command line, without `rudof`:

```
rudof> data examples/user.ttl
17 triple(s) loaded
```

`data`, `shex`, `shacl`, `dctap`, `pgschema` and `service` load a resource and, on the command line, print it in full. In the shell, these commands print a short line like this instead, when they load something new. Because of this, a session that runs several of them stays readable.

To see the full output, use `-o`/`--output-file` to write it to a file (see [Redirecting one command's output](#redirecting-one-commands-output)). You can also run the command without arguments afterwards to show what is loaded (see below).

If a command hits an internal bug, the shell reports it as a normal error (`Error: ...`) and continues. The data and schemas that were already loaded stay loaded.

## Multi-line input
If a line ends with an open quote, the shell does not run it. It reads more lines, with a `   ... ` continuation prompt, until the quote closes. You can type a multi-line value directly at the prompt, for example a SPARQL query for `-q`, without a separate file:

```
rudof> query -q 'SELECT ?s ?p ?o WHERE {
   ... ?s ?p ?o .
   ... }' examples/user.ttl
```

If you press Ctrl-D while a quote is open, the shell discards the command and writes a warning.

Ctrl-J inserts a newline instead of running the line. Use it with a command from the history (↑) whose quotes are already balanced. Enter runs such a command immediately. Ctrl-J lets you add more lines first. Alt-Enter does the same in terminals that pass it to the shell. Some terminals use Alt-Enter for their own functions, so Ctrl-J is the reliable choice.

## State persists across commands
Load data and a schema in separate lines, then validate without repeating either:

```
rudof> data examples/user.ttl
17 triple(s) loaded
rudof> shex examples/user.shex
1 shape(s) loaded
rudof> shex-validate -n :a -l :User
╭──────┬───────┬────────┬───────────────────────╮
│ Node │ Shape │ Status │ Summary               │
├──────┼───────┼────────┼───────────────────────┤
│ :a   │ :User │ OK     │ Shape passed :a@:User │
╰──────┴───────┴────────┴───────────────────────╯
```

A command with no arguments shows what is loaded:

```
rudof> data
@prefix : <http://example.org/> .
...
```

### Loading `data` again: replace, or merge

On the command line, each process runs one `data` command. The shell can run several `data` commands in the same session. A second `data FILE` replaces the RDF or property graph data that is loaded, and does not merge with it. This applies only to the shell, because nothing in `data FILE` suggests that it adds data:

```
rudof> data examples/user.ttl
17 triple(s) loaded
rudof> data examples/simple.ttl
14 triple(s) loaded
rudof> data
@prefix ... # only examples/simple.ttl's data
```

Add `--merge` to merge into the currently loaded data instead:

```
rudof> data examples/user.ttl
17 triple(s) loaded
rudof> data examples/simple.ttl --merge
31 triple(s) loaded
rudof> data
@prefix ... # both files' data
```

`--merge` only exists in the shell, not in the top-level `rudof data` command.

### Comparing the loaded data with another graph

[`compare --data1 A --data2 B`](./compare.md#comparing-rdf-data) compares two RDF graphs, as in the top-level CLI. In the shell `--data1` can be left out, to compare the loaded data (the first graph, not modified) with `--data2`:

```
rudof> data examples/user.ttl
17 triple(s) loaded
rudof> compare --data2 other.ttl
subgraph: the loaded data is contained in the given graph, but not the other way round (mode: injective)
rudof> compare --data2 other.ttl --subgraph-mode entailment
equivalent: the loaded data and the given graph contain each other, but are not isomorphic (mode: entailment)
```

## Bare resource shorthand
In the shell, some commands accept a single argument without its option:

- `shex`, `shacl`, `shapemap`, `pgschema`, `dctap`, `service`, `materialize`, `generate` and `rdf-config`: the argument is the value of `-s`.
- `node`: the argument is the value of `-n`.
- `sparql`: the argument is the value of `-q`.

```
rudof> shex examples/user.shex
```

is the same as:

```
rudof> shex -s examples/user.shex
```

```
rudof> node :a
```

is the same as:

```
rudof> node -n :a
```

## Redirecting one command's output
`-o` (`--output-file`) writes the output of one command to a file. The other commands still write to the terminal:

```
rudof> data examples/user.ttl -o out.ttl
Output saved in out.ttl
```

## Working with a LadybugDB database
[`connect`](./connect.md), [`ddl`](./ddl.md), [`load`](./load.md) and [`query --dialect cypher`](./connect.md#querying-with-cypher) work in the shell in the same way as on the command line. They are normal subcommands, like `data` or `shex`. `ddl` has no state: it prints the DDL for the data given on the line. So it needs no `connect` first:

```
rudof> ddl examples/user.ttl --dialect cypher
CREATE NODE TABLE Person (id STRING, knows STRING, name STRING, status STRING, PRIMARY KEY(id));
CREATE REL TABLE knows (FROM Person TO Person);
```

`connect`, `load` and `query --dialect cypher` do not use the data of the session. `connect` writes the database path to a connection file (`.rudof-connection.toml` by default), and `load` and `query --dialect cypher` read it. This file carries the connection from one shell line to the next, in the same way as between separate `rudof` runs on the command line:

```
rudof> connect examples/db.lbug
LadybugDB database opened successfully
  Path: examples/db.lbug
  Builder storage version: 43
  Library source: release:LadybugDB/ladybug/latest
  Connection details stored in '.rudof-connection.toml' (used by `load` and `query --dialect cypher`)
rudof> load examples/user_no_errors.ttl --shapes examples/user_shapes.ttl
Loaded 19 triples from RDF data
...
  ✓ Load complete!
rudof> query --dialect cypher -q "MATCH (n:Person) RETURN n.name"
Query result (5 tuples, 1 columns):
...
```

`-q`/`--query` takes the query, as for SPARQL: a file, a URL, `-` for stdin, or the query text inline. `--dialect` tells how to read it. `--db`, `--connection` and `--read-only` are errors without `--dialect cypher`, because they have no meaning for a SPARQL query.

The connection is in the file, not in the session, so `reset` and `reset all` do not change it. To clear it, delete the file. To use another database for one line, add `--connection <FILE>` or `--db <PATH>`.

## Selecting a SPARQL endpoint
`endpoint` shows the endpoint activated in the session, if any:

```
rudof> endpoint
No endpoint is currently active.
Use 'endpoint NAME' to activate one.
Registered endpoints: DBpedia, UniProt, Wikidata, Wikidata_qlever, mardi, togoid
```

`endpoint NAME` activates an endpoint registered in the [TOML configuration](../general/configuration.md) for the rest of the session. `NAME` is not case sensitive, so `wikidata`, `Wikidata` and `WikiData` activate the same endpoint. The shell always shows the registered name:

```
rudof> endpoint wikidata
Active endpoint: Wikidata (https://query.wikidata.org/sparql)
```

Commands that query RDF data reuse it without needing `--endpoint`/`-e`:

```
rudof> query -q "select ?label where { <http://www.wikidata.org/entity/Q80> <http://www.w3.org/2000/01/rdf-schema#label> ?label . filter(lang(?label) = 'en') } limit 1"
╭───┬──────────────────────╮
│   │ ?label               │
├───┼──────────────────────┤
│ 1 │ "Tim Berners-Lee"@en │
╰───┴──────────────────────╯
```

See the [RDF backend (`--backend`) reference](../guides/backends.md) for how named endpoints are registered.

### Registering a new endpoint from a file

`endpoint FILE.toml` registers a new endpoint from a local TOML file and activates it. The file has the same format as one `[rdf.endpoints.<name>]` table (see the [configuration reference](../references/config.md#rdfendpointsname)): `name`, `query_url`, an optional `update_url` and an optional `[prefixmap]`. rudof registers the endpoint under its `name` field:

```
rudof> endpoint my-endpoint.toml
Registered endpoint 'My Endpoint' from my-endpoint.toml
Active endpoint: My Endpoint (https://example.org/sparql)
```

Like `config set`, this applies only to the session. rudof does not write it to `rudof.toml`. To keep it, save the effective configuration, which now includes the endpoint, with `rudof config -o rudof.toml`.

The [default endpoints](../references/config.md#rdfendpointsname) are files of the same format, in the folder [`rudof_rdf/endpoints/`](https://github.com/rudof-project/rudof/tree/master/rudof_rdf/endpoints) of the repository. To propose a new default endpoint, add a file there and open a pull request.

## Default prefixes
`prefixes` manages a list of default prefix declarations for the session. When you load Turtle with `data` or `shacl`, ShExC with `shex`, or SPARQL with `query`, rudof resolves undeclared aliases with these defaults. Without them, the text does not parse. The declarations of a document always have priority: a default only fills in an alias that the document does not declare.

`node` and `shapemap` need no separate lookup. They resolve prefixed selectors with the prefix map of the loaded data or schema, so they get the same result.

With no argument, `prefixes` shows the current default prefix declarations:

```
rudof> prefixes
No default prefixes are defined.
```

`prefixes add ALIAS IRI` adds a prefix. If the alias exists, the new IRI replaces the old one:

```
rudof> prefixes add rdf http://www.w3.org/1999/02/22-rdf-syntax-ns#
Added prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
rudof> prefixes
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
```

If you want to add the default (empty) prefix, use:

```
rudof> prefixes add "" http://example.org/
Added prefix : <http://example.org/>
```

`prefixes rm ALIAS` removes one:

```
rudof> prefixes rm rdf
Removed prefix rdf
```

`prefixes rename OLD NEW` renames an alias, keeping its IRI. `prefixes copy OLD NEW` adds a new alias for the same IRI, keeping the original alias too:

```
rudof> prefixes add rdf http://www.w3.org/1999/02/22-rdf-syntax-ns#
rudof> prefixes rename rdf rdf1
Renamed prefix rdf to rdf1
rudof> prefixes copy rdf1 rdf
Copied prefix rdf1 to rdf
```

For example, Turtle data that uses an undeclared `p:` alias does not parse. If you add `p` as a default prefix first, the alias resolves:

```
rudof> data "p:a p:name \"Alice\" ."
Error: Data error: Failed to parse RDF data from 'string' [...]: The prefix p: has not been declared
rudof> prefixes add p http://example.org/
Added prefix p: <http://example.org/>
rudof> data "p:a p:name \"Alice\" ."
1 triple(s) loaded
```

### Resolving a resource argument from a prefix

These resource arguments can be a prefixed name (`alias:local`) instead of a full path or URL:

- `-s` (or its [short form](#bare-resource-shorthand)) of `shex`, `shacl`, `dctap`, `pgschema`, `service`, `rdf-config`, `generate` and `materialize`.
- `-q` of `sparql`.
- `-m` of `shapemap`.

rudof expands the name with a known prefix before it loads the resource. For example, the default Wikidata endpoint includes the `es` prefix, for `https://www.wikidata.org/wiki/Special:EntitySchemaText/`:

```
rudof> endpoint wikidata
Active endpoint: Wikidata (https://query.wikidata.org/sparql)
rudof> shex es:E10
3 shape(s) loaded
```

This command fetched `https://www.wikidata.org/wiki/Special:EntitySchemaText/E10`. rudof expanded `es:E10` with the prefixes of the active endpoint. rudof looks first in the [default prefixes](#default-prefixes) of the session, and then in the prefixes of the active endpoint, if there is one:

```
rudof> prefixes add ents https://www.wikidata.org/wiki/Special:EntitySchemaText/
Added prefix ents: <https://www.wikidata.org/wiki/Special:EntitySchemaText/>
rudof> shex ents:E10
3 shape(s) loaded
```

rudof does not change a value that is already a URL, an existing file path or `-`, or a value whose alias is not registered. This does not apply to the identifier argument of `node`. That argument is an RDF term, resolved with the prefixes of the loaded document, not a resource to fetch.

## Clearing session state
`reset` (no argument, or `reset all`) clears every piece of session state and starts fresh:

```
rudof> data examples/user.ttl
17 triple(s) loaded
rudof> shex examples/user.shex
1 shape(s) loaded
rudof> reset
Reset all session state.
rudof> data
Error: Data error: No data loaded
```

`reset TARGET` clears one piece of state and keeps the rest of the session. The targets are `data`, `shex`, `shex-validation`, `shacl`, `shacl-validation`, `pgschema`, `pgschema-validation`, `shapemap`, `dctap`, `service`, `query`, `sparql`, `typemap`, `rdf-config`, `rules` and `endpoint`. `sparql` clears only the loaded query text. `query` clears the loaded query and its results. To clear several, give several targets:

```
rudof> shex examples/user.shex
1 shape(s) loaded
rudof> reset shex
Reset: shex.
rudof> shex
Error: ShEx error: No ShEx schema loaded
```

`reset shex` does not change the data loaded earlier in the session. To clear several pieces of state, give several targets, for example `reset data shex`.

The `shex`, `shacl` and `pgschema` targets unload only the schema. The loaded ShapeMap or type map and the validation results stay. The `*-validation` targets clear more: the validation results, the schema and the ShapeMap or type map. After them, `shex-validate`, `shacl-validate` or `pgschema-validate` starts from a clean state.

## Running system shell commands
A line starting with `!` runs the rest of the line in the system shell:

```
rudof> !ls examples
```

`!cd DIR` changes the folder of that one subshell only. It does not change the folder of the `rudof shell` session. To change the folder of the shell, use the `cd` command below.

## Changing directory
`cd` with no argument prints the working directory of the shell. `cd DIR` changes it:

```
rudof> cd
/home/user/project
rudof> cd examples
rudof> data user.ttl
17 triple(s) loaded
```

Unlike `!cd DIR`, this changes the working directory of the process. Later relative paths (`data FILE`, `shex FILE`, `!ls` and others) use the new folder for the rest of the session.

## Built-in commands
| Command | Effect |
|---|---|
| `help`, `?` | List the available subcommands |
| `exit`, `quit` | Exit the shell |
| `!<command>` | Run `<command>` in the system shell |
| `cd [DIR]` | Show, or change, the shell's current directory (affects later relative paths and `!<command>`) |
| `endpoint [NAME]` | Show the active endpoint, or activate a registered one |
| `reset [TARGET...]` | Clear session state, one or more targets, or everything with no argument |
| `prefixes [add\|rm\|rename\|copy ...]` | Show, or manage, the default prefix declarations |
| `resolvers [clear]` | List built-in external-shape resolver kinds, or reset the session's resolver chain |

## History and completion
The shell saves the lines in `~/.rudof_history` between sessions.

Tab completes:

- Subcommand names. If several names match, the first Tab lists them all. For example, `sh` + Tab lists `shex`, `shacl`, `shapemap`, `shell` and others.
- The argument of `endpoint`, with the endpoint names of the [TOML configuration](../general/configuration.md). The match is not case sensitive, so `wiki` + Tab matches `Wikidata`.
- The `KEY` argument of `config get` and `config set`, with every dotted key path of the effective configuration (see the [configuration reference](../references/config.md)). For example, `config get shex_validator.` + Tab lists `shex_validator.check_negation`, `shex_validator.width`, `shex_validator.shapemap` and others.

For the other subcommands, Tab completes option names: `shex --viz` + Tab gives `--viz-engine`. For an option with a fixed set of values, Tab also completes the value, in long and short form:

```
rudof> shex --viz-engine <TAB>
graphviz  plantuml
rudof> data -r sv<TAB>
rudof> data -r svg
```

This works for the options of every subcommand, because it uses the same option metadata as `--help`. An option that takes a free value, such as a file path or a string, gets filename completion, like any other argument. The only exception is the `VALUE` of `config set logging.level`, which completes from its fixed list: `error`, `warn`, `info`, `debug` and `trace`.

## Exiting
Type `exit` or `quit`, or press Ctrl-D.

## See also

- [Command line reference](./index.md): all the commands that you can use in the shell.
- [`rudof infer`](./infer.md#use-infer-in-the-shell): rules in the shell.
- [Configuration](../general/configuration.md): the settings that the shell reads at startup.

## Options

```text
$ rudof shell --help
Start an interactive shell (REPL) session

Usage: rudof shell [OPTIONS]

Options:
  -c, --config-file <FILE>  Config file name
  -o, --output-file <FILE>  Output file name, default = terminal
      --force-overwrite     Force overwrite to output file if it already exists
  -h, --help                Print help
```

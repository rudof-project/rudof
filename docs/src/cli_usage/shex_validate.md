# rudof shex-validate

This command can be used to validate RDF data using ShEx. This is a specific command for ShEx.

## Examples
### Validate data using a ShEx schema and ShapeMap

```sh
$ rudof shex-validate -s examples/user.shex -m examples/user.sm examples/user.ttl

╭──────┬───────┬────────┬──────────────────────────────────────────────────────────────────────────╮
│ Node │ Shape │ Status │ Summary                                                                  │
├──────┼───────┼────────┼──────────────────────────────────────────────────────────────────────────┤
│ :a   │ :User │ OK     │ Shape passed :a@:User                                                    │
├──────┼───────┼────────┼──────────────────────────────────────────────────────────────────────────┤
│ :b   │ :User │ OK     │ Shape passed :b@:User                                                    │
├──────┼───────┼────────┼──────────────────────────────────────────────────────────────────────────┤
│ :c   │ :User │ OK     │ Shape passed :c@:User                                                    │
├──────┼───────┼────────┼──────────────────────────────────────────────────────────────────────────┤
│ :d   │ :User │ FAIL   │ property schema:name: Datatype error: found xsd:integer, expected xsd:s… │
├──────┼───────┼────────┼──────────────────────────────────────────────────────────────────────────┤
│ :e   │ :User │ FAIL   │ property schema:knows value :d does not conform to :User                 │
├──────┼───────┼────────┼──────────────────────────────────────────────────────────────────────────┤
│ :f   │ :User │ FAIL   │ property schema:name: expected exactly 1 value, found 0 (at @:User~sche… │
╰──────┴───────┴────────┴──────────────────────────────────────────────────────────────────────────╯

:d@:User FAIL
  :d does not conform to :User: property schema:name: Datatype error: found xsd:integer, expected xsd:string, lexical form "23"^^xsd:integer (at @:User~schema:name)

:e@:User FAIL
  :e does not conform to :User
  └── property schema:knows value :d does not conform to :User
      └── property schema:name: Datatype error: found xsd:integer, expected xsd:string, lexical form "23"^^xsd:integer (at @:User~schema:name)

:f@:User FAIL
  :f does not conform to :User: property schema:name: expected exactly 1 value, found 0 (at @:User~schema:name)
```

### Reading the results

The default result format, `details`, prints a table with one row per node and shape. The
`Summary` column shows why a node does not conform, in one line. The table does not repeat the
node and the shape, and it cuts a long summary with `…`.

A result that does not fit in its row is written in full below the table, under
`node@shape status`. These lines are not wrapped. When a node does not conform for one reason, the
result is one line. When there are more reasons, or a reason that depends on another node, the
result is a tree:

```text
:e does not conform to :User                                        <- the node and the shape
└── property schema:knows value :d does not conform to :User        <- a value that fails a shape
    └── property schema:name: Datatype error: ... (at @:User~schema:name)   <- why the value fails
```

To write all the details in the table, use `--details-layout table`. The last column is then `Details`. Each result is written in full in its row, wrapped to the width of the terminal, and nothing comes after the table. The default is `--details-layout below`.

```sh
rudof shex-validate -s examples/user.shex -m examples/user.sm --details-layout table examples/user.ttl
```

Each line that names a triple constraint ends with `(at PATH)`. `PATH` is the
[ShExPath](../guides/shexpath.md) of the triple constraint in the schema, for example
`@:User~schema:name`. Give the path to [`shex-path`](shex_path.md) to see the constraint:

```sh
rudof shex-path -s examples/user.shex -p "@:User~schema:name"
```

If a shape has more than one triple constraint on the same predicate, the line also tells which one fails, for example `(2nd :code constraint, at @:Product~:code/self::[1])`. A triple constraint with a label is named by its label, for example `$:knowsLabel`. An anonymous shape is named by its path. For example, the shape inside a triple constraint can be `@:Order~:item/valueExpr`, and a branch of an `OR` can be `@:Contact/shapeExprs/*[0]`.

The `json` result format gives the same text in the `error` of each entry of `appInfo.info`. Each
entry also has two more fields:

- `path`: the ShExPath of the place where the error is. If the error names one triple constraint,
  this is that constraint. If not, it is the shape.
- `paths`: the ShExPaths of all the shapes and triple constraints that the error names, from the
  outermost to the innermost.

```json
{
  "error": ":f does not conform to :User: property schema:name: expected exactly 1 value, found 0 (at @:User~schema:name)",
  "path": "@:User~schema:name",
  "paths": ["@:User", "@:User~schema:name"]
}
```

The paths use the prefixes of the schema. Thus, you can evaluate them against the schema.

### Validate data using ShEx schema, a node and a shape

```sh
$ rudof shex-validate -s examples/user.shex -n "http://example.org/a" -l "http://example.org/User" examples/user.ttl

╭──────┬───────┬────────┬───────────────────────╮
│ Node │ Shape │ Status │ Summary               │
├──────┼───────┼────────┼───────────────────────┤
│ :a   │ :User │ OK     │ Shape passed :a@:User │
╰──────┴───────┴────────┴───────────────────────╯
```

### Show the triples that the validation reads

Use `--statistics` to show these numbers:

- The number of triples that the validation reads. This number includes duplicates.
- The number of distinct triples.
- The number of valid triples and the number of invalid triples. Refer to [Extract the valid and invalid subgraphs](#extract-the-valid-and-invalid-subgraphs).

The numbers include only the arcs that the validator gets from the data.

`--statistics` counts the valid and invalid triples, but it does not keep them. To keep them, use `--valid` or `--invalid`.

Use `--visited <FILE>` to write the triples that the validation reads to a file. The default format is `turtle`. To change the format, use `--visited-format`.

```sh
$ rudof shex-validate -s examples/user.shex -n "http://example.org/a" -l "http://example.org/User" examples/user.ttl --statistics --visited a.ttl

╭──────┬───────┬────────┬───────────────────────╮
│ Node │ Shape │ Status │ Summary               │
├──────┼───────┼────────┼───────────────────────┤
│ :a   │ :User │ OK     │ Shape passed :a@:User │
╰──────┴───────┴────────┴───────────────────────╯
Triples read: 12 (distinct: 9)
Valid triples: 9
Invalid triples: 0
```

> [!NOTE]
> `--validated-graph` and `--validated-graph-format` are the old names of `--visited` and `--visited-format`. You can continue to use the old names.

### Extract the valid and invalid subgraphs

The triples that the validation reads can include triples of nodes that do not conform. Use these options to write only a part of the triples:

- `--valid <FILE>` writes the valid subgraph to a file.
- `--invalid <FILE>` writes the invalid subgraph to a file.

The valid subgraph contains these triples:

- The triples that the triple constraints of a conformant `(node, shape)` pair match.
- The valid triples of each node that a conformant pair refers to with a shape reference. This rule applies again to the referenced pairs.

The valid subgraph does not contain these triples:

- The triples of a pair that does not conform.
- The values of an `EXTRA` predicate that no triple constraint matches.
- The triples that the validator examines for a `NOT` expression.

The invalid subgraph contains the triples that the validation reads and that are not in the valid subgraph. Thus, each triple that the validation reads is in one of the two subgraphs. If a conformant pair matches a triple, the triple is valid. This is also true when the validator reads the same triple for a pair that does not conform.

Each output has a format option: `--visited-format`, `--valid-format` and `--invalid-format`. The default format is `turtle`. A Turtle output declares the prefixes of the data. You can write the three outputs with one command.

#### Example

This is the schema:

```shex
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string }
```

This is the data:

```turtle
prefix : <http://example.org/>
:alice :name "Alice" ; :email "alice@example.org" .
:bob :name "Robert", "Bob" ; :email "bob@example.org" .
```

The shape map `map.sm` contains `:alice@:Person, :bob@:Person`. Bob has two names. Thus, Bob does not conform to `:Person`.

```sh
$ rudof shex-validate data.ttl -s schema.shex -m map.sm --valid valid.ttl --invalid invalid.nt --invalid-format ntriples
```

The file `valid.ttl` contains only the name of Alice:

```turtle
@prefix : <http://example.org/> .
:alice :name "Alice" .
```

The file `invalid.nt` contains the two names of Bob:

```text
<http://example.org/bob> <http://example.org/name> "Bob" .
<http://example.org/bob> <http://example.org/name> "Robert" .
```

These options also work in the [shell](shell.md). There, this command uses the data and the schema that the shell loaded:

```sh
rudof> shex-validate -m map.sm --statistics --valid valid.ttl --invalid invalid.ttl
```

### Validate RDF 1.2 data

A ShEx schema can have constraints about triple terms, reifiers and base directions. Refer to [ShEx for RDF 1.2](../guides/shex-rdf12.md).

## Precompiled schemas
For workloads that validate against the same schema many times the AST to IR compilation step can be
done once and cached to a file. See the [precompiled ShEx schemas how-to](../guides/precompiled-shex-schemas.md)
for the full workflow.

### Loading a precompiled cache

`--compiled-schema <FILE>` replaces `--schema`. Conflicts with `--schema`, `--schema-format`,
`--base-schema`, and `--external-resolver`.

```sh
rudof shex-validate \
  --compiled-schema user.ircache \
  --shapemap examples/user.sm \
  examples/user.ttl
```

`binary` is also a normal value of `-f`/`--schema-format`. So `-s`/`--schema` with it also loads a cache, with no special option:

```sh
rudof shex-validate \
  --schema user.ircache --schema-format binary \
  --shapemap examples/user.sm \
  examples/user.ttl
```

### Compiling as a side-effect

`--compile-to <FILE>` can be passed alongside `--schema`. Subsequent runs can then drop `--schema` and `--compile-to` and use
`--compiled-schema` instead.

```sh
rudof shex-validate \
  --schema examples/user.shex \
  --compile-to user.ircache \
  --shapemap examples/user.sm \
  examples/user.ttl
```

## External-shape resolvers
A ShEx schema can declare a shape as `EXTERNAL`. Its definition is outside the schema, and the implementation decides how to resolve it. By default, rudof rejects every `EXTERNAL` shape with the built-in `reject-all` resolver. So the validation against an external shape without a replacement always fails.

Without any resolver, `:alice` already fails because `:Address` is rejected outright:

```sh
$ rudof shex-validate -s examples/person.shex -n "http://example.org/alice" -l "http://example.org/Person" examples/person.ttl

╭────────┬─────────┬────────┬──────────────────────────────────────────────────────────────────╮
│ Node   │ Shape   │ Status │ Summary                                                          │
├────────┼─────────┼────────┼──────────────────────────────────────────────────────────────────┤
│ :alice │ :Person │ FAIL   │ property :address value :alice_addr does not conform to :Address │
╰────────┴─────────┴────────┴──────────────────────────────────────────────────────────────────╯

:alice@:Person FAIL
  :alice does not conform to :Person
  └── property :address value :alice_addr does not conform to :Address
      └── resolver reject-all rejected EXTERNAL shape :Address: no resolver supplied a definition
```

Use `--external-resolver` to add resolvers that replace or judge `EXTERNAL` shapes. You can repeat it. rudof asks the most recently added resolver first. The default `reject-all` resolver is always last.

### Listing the available resolver kinds

```sh
$ rudof shex-validate --list-external-resolvers

Available external-shape resolvers:

  reject-all         Reject any EXTERNAL shape that no earlier resolver claimed
  schema:<path>      Substitute EXTERNAL shape declarations using definitions from a ShEx file
```

When `--list-external-resolvers` is set, the other arguments (including `--schema`) are not required.

### `schema:<path>`

The `schema` resolver loads a separate ShEx file. During the compilation from AST to IR, it replaces each `EXTERNAL` shape declaration of the main schema with the matching definition from that file.

With the externs file plugged in, `:alice` validates and `:bob` still fails because his address is missing `:city`:

```sh
$ rudof shex-validate -s examples/person.shex --external-resolver schema:examples/address.shex -n "http://example.org/alice" -l "http://example.org/Person" examples/person.ttl

╭────────┬─────────┬────────┬─────────────────────────────╮
│ Node   │ Shape   │ Status │ Summary                     │
├────────┼─────────┼────────┼─────────────────────────────┤
│ :alice │ :Person │ OK     │ Shape passed :alice@:Person │
╰────────┴─────────┴────────┴─────────────────────────────╯

$ rudof shex-validate -s examples/person.shex --external-resolver schema:examples/address.shex -n "http://example.org/bob" -l "http://example.org/Person" examples/person.ttl

╭──────┬─────────┬────────┬────────────────────────────────────────────────────────────────╮
│ Node │ Shape   │ Status │ Summary                                                        │
├──────┼─────────┼────────┼────────────────────────────────────────────────────────────────┤
│ :bob │ :Person │ FAIL   │ property :address value :bob_addr does not conform to :Address │
╰──────┴─────────┴────────┴────────────────────────────────────────────────────────────────╯

:bob@:Person FAIL
  :bob does not conform to :Person
  └── property :address value :bob_addr does not conform to :Address
      └── property :city: expected exactly 1 value, found 0 (at @:Address~:city)
```

### Invalid specs

A malformed spec is reported up-front with a hint listing the recognised kinds:

```sh
$ rudof shex-validate -s examples/person.shex --external-resolver bogus examples/person.ttl

Error: ShEx error: Invalid external-shape resolver spec 'bogus': Unknown external resolver kind 'bogus'. Available kinds: reject-all, schema
```

## IRI normalization modes
The `--node` and `--shape-label` values are parsed as ShapeMap selectors, which normally require IRIs to be enclosed in angle brackets (`<http://example.org/Alice>`). `rudof` supports two modes to control how plain strings are handled.

### Lax mode (default)

In lax mode any string that contains `://` and is not already wrapped in `<>` is automatically wrapped before parsing:

```sh
# Equivalent in lax mode:
rudof shex-validate -s schema.shex -n "http://example.org/a" -l "http://example.org/User" data.ttl
rudof shex-validate -s schema.shex -n "<http://example.org/a>" -l "<http://example.org/User>" data.ttl
```

Limitations: the `://` rule does not recognize IRIs without `://`, such as URNs, `mailto:` and `data:` IRIs. It can also take a prefixed name that contains `://` for an IRI. See [IRI normalization](../guides/iri-normalization.md).

### Strict mode

Pass `--strict-iris` to require angle brackets on every IRI. Bare IRIs produce a parse error immediately.

```sh
rudof shex-validate -s schema.shex \
  -n "<http://example.org/a>" \
  -l "<http://example.org/User>" \
  data.ttl --strict-iris
```

Use strict mode in automated pipelines or when the data contains non-`http` IRI schemes.

## Wikibase endpoints

For a Wikibase endpoint (Wikidata, MaRDI and others), `--strategy dereference` is an alternative to SPARQL. It fetches the IRI of each node directly over HTTP. See [Alternative endpoint access](../guides/backends.md#alternative-endpoint-access---strategy-wikibase-instances) in the RDF backends guide.

## Options

```text
$ rudof shex-validate --help
Validate RDF using ShEx schemas

Usage: rudof shex-validate [OPTIONS] [DATA]...

Arguments:
  [DATA]...


Options:
  -s, --schema <INPUT>
          Schema file name, URI or - (for stdin). If omitted, reuses the currently loaded schema

      --compiled-schema <FILE>
          Precompiled ShEx SchemaIR cache file.

      --compile-to <FILE>
          Compile the ShEx schema and write the precompiled SchemaIR cache to FILE.

  -f, --schema-format <FORMAT>
          ShEx Schema format

          [default: shexc]
          [possible values: internal, simple, shexc, shexj, json, jsonld, turtle, ntriples, rdfxml, trig, n3, nquads, plantuml, svg, png, binary]

  -m, --shapemap <INPUT>
          ShapeMap

      --shapemap-format <FORMAT>
          ShapeMap format

          [possible values: compact, internal, json, details, csv]

  -n, --node <NODE>
          Node to validate

      --sort_by <SORT_MODE>
          Sort result by (default = node)

          [default: node]
          [possible values: node, shape, status, details]

  -l, --shape-label <LABEL>
          shape label (default = START)

  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --base-schema <IRI>
          Base Schema (used to resolve relative IRIs in Schema)

      --base-data <IRI>
          Base RDF Data IRI (used to resolve relative IRIs in RDF data)

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -r, --result-format <FORMAT>
          Output result format

          [default: details]
          [possible values: details, turtle, ntriples, rdfxml, trig, n3, nquads, compact, json, csv]

      --details-layout <LAYOUT>
          Where the details result format writes the details of each result: 'below' (default) writes a summary in each row and the details below the table, 'table' writes all the details in the table

          [default: below]
          [possible values: below, table]

      --map-state <FILE>
          MapState file name

      --max-steps <NUMBER>
          max steps to run during validation

          [default: 1000]

      --strategy <STRATEGY>
          How -e/--endpoint answers lookups: sparql (default) or dereference. 'dereference' fetches each entity IRI directly over HTTP instead of querying the SPARQL service — useful for Wikibase endpoints like Wikidata or MaRDI, where every entity is itself dereferenceable. No effect without -e/--endpoint.

          [default: sparql]
          [possible values: sparql, dereference]

      --strict-iris
          Require <> brackets around IRIs (strict mode). By default bare http://… IRIs are accepted (lax mode).

      --external-resolver <SPEC>
          External-shape resolver spec. Repeatable. Syntax: <kind>[:<arg>]. Built-in kinds: 'reject-all', 'schema:<path>'. Use --list-external-resolvers to enumerate.

      --list-external-resolvers
          Print the available external-shape resolver kinds and exit

      --show-intermediate-results
          Print each (node, shape) result as soon as it's computed, instead of only the final report

      --statistics
          Show the number of triples that the validation reads, the number of distinct triples, and the number of valid and invalid triples

      --visited <FILE>
          Write all the triples that the validation reads to FILE

      --visited-format <FORMAT>
          RDF format of the --visited file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --valid <FILE>
          Write the valid subgraph to FILE: the triples that the conformant node/shape pairs match

      --valid-format <FORMAT>
          RDF format of the --valid file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --invalid <FILE>
          Write the invalid subgraph to FILE: the triples that the validation reads and that are not valid

      --invalid-format <FORMAT>
          RDF format of the --invalid file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

  -c, --config-file <FILE>
          Config file name

  -o, --output-file <FILE>
          Output file name, default = terminal

      --force-overwrite
          Force overwrite to output file if it already exists

      --backend <BACKEND>
          Choose which backend to load the input into.

          - `memory` (default): parse into an in-process oxrdf::Graph. - `qlever`: launch a local QLever Docker container and index the input on disk. Requires the binary to be built with the `qlever` feature. - `lbug`: the connected LadybugDB property graph database (see `rudof connect`). Accepted here but not yet functional: rudof can derive a property graph from RDF (`load`/`ddl`) but cannot yet read one back out as RDF triples. - `endpoint=<URL_OR_NAME>`: query an external SPARQL endpoint by URL or by the name of an endpoint registered in the TOML config. See also the `--endpoint` / `-e` shortcut.

  -e, --endpoint <URL_OR_NAME>
          Shortcut for `--backend endpoint=<URL_OR_NAME>`.

          Accepts either a full SPARQL endpoint URL or the name of an endpoint registered in the TOML config. Mutually exclusive with `--backend`.

      --min-request-interval <MS>
          Minimum milliseconds between two requests to the SPARQL endpoint (-e/--endpoint only); default: the endpoint's configured value, else 1100 for remote hosts and 0 for localhost

      --max-concurrent-requests <N>
          Maximum requests in flight at once to the SPARQL endpoint (-e/--endpoint only); default 1

      --max-nodes-per-query <N>
          Maximum nodes fetched per SPARQL query when prefetching a shapemap's nodes (-e/--endpoint only); 1 disables batching; default 20

      --qlever-index-dir <DIR>
          Directory for the QLever on-disk index, overriding `[rdf.qlever] index_dir` from the TOML config.

          Only meaningful with `--backend qlever`. Naming a directory explicitly is how you find out (and share) where an index lives: pass the same directory again — from this machine or another rudof session pointed at the same path (e.g. a shared/mounted volume) — and the idempotent build step is skipped, going straight to serving. When unset, rudof resolves a per-input fingerprinted path under the platform cache dir and logs it at startup.

      --html-extract <MODE>
          RDF to read from HTML data: microdata, rdfa, jsonld or any (default: the config, else any)

          [possible values: microdata, rdfa, jsonld, any]

  -h, --help
          Print help (see a summary with '-h')
```

## See also

- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

# rudof validate

`rudof validate` validates data with ShEx, SHACL or PG-Schema. It is one command for the three languages. `--mode` (`-M`) selects the language:

| `--mode` | Language | The same as |
| --- | --- | --- |
| `shex` (default) | ShEx | [`shex-validate`](./shex_validate.md) |
| `shacl` | SHACL | [`shacl-validate`](./shacl_validate.md) |
| `pgschema` | PG-Schema | [`pgschema-validate`](./pgschema_validate.md) |

The commands below use the files of the [examples folder](https://github.com/rudof-project/rudof/tree/master/examples).

## Validate with ShEx

`-s` gives the schema, and `-m` gives the ShapeMap:

```sh
$ rudof validate -s examples/user.shex -m examples/user.sm examples/user.ttl -r compact
╭──────┬───────┬────────╮
│ Node │ Shape │ Status │
├──────┼───────┼────────┤
│ :a   │ :User │ OK     │
├──────┼───────┼────────┤
│ :b   │ :User │ OK     │
├──────┼───────┼────────┤
│ :c   │ :User │ OK     │
├──────┼───────┼────────┤
│ :d   │ :User │ FAIL   │
├──────┼───────┼────────┤
│ :e   │ :User │ FAIL   │
├──────┼───────┼────────┤
│ :f   │ :User │ FAIL   │
╰──────┴───────┴────────╯
```

## Validate with SHACL

The default schema format is ShExC. So give the format of the shapes with `-f`:

```sh
$ rudof validate -M shacl -f turtle -s examples/book.ttl examples/book_conformant.ttl
No Errors found
```

## Validate a property graph

Give the format of the data with `-t pg`, and the type map with `-m`:

```sh
rudof validate -M pgschema -s examples/property_graphs/demo.pgs -t pg -m examples/property_graphs/demo.map examples/property_graphs/demo.pg
```

## Type the ShapeMap

You can try several ShapeMaps with the same data and the same schema. Use a hyphen (`-`) to read the ShapeMap from the standard input:

```sh
$ echo ':a@:User, :d@:User' | rudof validate -s examples/user.shex -m - examples/user.ttl -r compact
╭──────┬───────┬────────╮
│ Node │ Shape │ Status │
├──────┼───────┼────────┤
│ :a   │ :User │ OK     │
├──────┼───────┼────────┤
│ :d   │ :User │ FAIL   │
╰──────┴───────┴────────╯
```

If you do not use a pipe, type the ShapeMap in the terminal, and then press Ctrl + D.

You can also use `-n` and `-l` to give one node and one shape:

```sh
$ rudof validate -s examples/user.shex -n :a -l :User examples/user.ttl
╭──────┬───────┬────────╮
│ Node │ Shape │ Status │
├──────┼───────┼────────┤
│ :a   │ :User │ OK     │
╰──────┴───────┴────────╯
```

## Use the loaded schema

In [`rudof shell`](./shell.md), `--schema` is optional. Without it, `validate` uses the schema that is already loaded.

## Options

```text
$ rudof validate --help
Validate RDF data using ShEx or SHACL

Usage: rudof validate [OPTIONS] [DATA]...

Arguments:
  [DATA]...


Options:
  -M, --mode <MODE>
          Validation mode (ShEx or SHACL)

          [default: shex]
          [possible values: shex, shacl, pgschema]

  -s, --schema <INPUT>
          Schema used for validatio, FILE, URI or - for stdin

  -f, --schema-format <FORMAT>
          Schema format

          [default: shexc]
          [possible values: internal, simple, shexc, shexj, json, jsonld, turtle, ntriples, rdfxml, trig, n3, nquads, plantuml, svg, png, html, binary]

  -m, --shapemap <INPUT>
          ShapeMap used for validation, FILE, URI or - for stdin

      --shapemap-format <FORMAT>
          ShapeMap format

          [default: compact]
          [possible values: compact, internal, json, details, csv]

      --base-data <IRI>
          Base IRI for data

      --base-schema <IRI>
          Base IRI for Schema

      --sort_by <SORT_MODE>
          Sort result by (default = node)

          [default: node]
          [possible values: node, details]

  -n, --node <NODE>
          Node to validate

  -l, --shape-label <LABEL>
          shape label (default = START)

  -t, --data-format <FORMAT>
          RDF Data format (default = turtle)

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --max-steps <NUMBER>
          max steps to run during validation

          [default: 1000]

  -S, --shacl-mode <MODE>
          SHACL validation mode (default = native)

          [default: native]
          [possible values: native, sparql]

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -r, --result-format <FORMAT>
          Output result format, default = compact

          [default: compact]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, compact, details, json, csv]

      --details-layout <LAYOUT>
          In ShEx mode, where the details result format writes the details of each result: 'below' (default) writes a summary in each row and the details below the table, 'table' writes all the details in the table

          [default: below]
          [possible values: below, table]

      --map-state <FILE>
          MapState file name

      --show-intermediate-results
          Print each (node, shape) result as soon as it's computed, instead of only the final report

      --statistics
          Show the number of triples that the validation reads and the number of distinct triples. and the number of valid and invalid triples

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

      --no-errors
          SHACL only: don't retain violations in the validation report (default: violations are kept)

      --with-evidences
          SHACL only: also retain evidence for why (node, shape) pairs conform (default: not kept)

      --evidences-shapes-only
          SHACL only, with --with-evidences: keep only the per-shape summary evidence, dropping the finer per-constraint-component evidence (default: keep everything)

      --recursion-semantics <MODE>
          SHACL only: whether to accept a shapes graph with a recursive (cyclic) shape reference, and how to resolve it: `lfp` (least fixed point, default) accepts it and assumes a node caught in the cycle does NOT conform unless proven otherwise; `gfp` (greatest fixed point) accepts it and assumes such a node DOES conform as long as that's self-consistent; `none` rejects it outright

          [possible values: none, lfp, gfp]

      --allow-service <BOOL>
          SHACL only: whether the SPARQL queries of the shapes can have SERVICE (default: true). With `false`, shapes with SERVICE are an error and no query runs

          [possible values: true, false]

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

- [`shex-validate`](./shex_validate.md): how to read the results, and more ShEx options.
- [`shacl-validate`](./shacl_validate.md): reports, and [recursive shapes](./shacl_validate.md#recursive-shapes) for `--recursion-semantics`.
- [`pgschema-validate`](./pgschema_validate.md): type maps for property graphs.
- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

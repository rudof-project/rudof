# rudof query

`rudof query` runs a SPARQL query on local files or on a SPARQL endpoint. To show a query without running it, see [`sparql`](./sparql.md).

## Query local files

The file `user.sparql` has this query:

```sparql
prefix : <http://example.org/>
prefix schema: <http://schema.org/>

select ?person ?name ?status where {
  ?person schema:name ?name ;
          :status ?status .
}
```

The file [`user.ttl`](https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/user.ttl) has this data:

```turtle
prefix : <http://example.org/>
prefix schema: <http://schema.org/>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>

:a a :Person ;
   schema:name  "Alice" ;
   :status      :Active ;
   schema:knows :a, :b  .

:b a :Person ;
   schema:name  "Bob"    ;
   :status      :Waiting ;
   schema:knows :c       .

:c a :Person ;
   :status      :Active ;
   schema:name  "Carol"  .

:d a :Person ;
   schema:name  23      .  # Should fail

:e a :Person ;
   schema:name  "Emily" ;  # Should fail
   schema:knows :d      .
```

This command runs the query on the data:

```sh
$ rudof query -q user.sparql user.ttl
╭───┬─────────┬─────────┬──────────╮
│   │ ?person │ ?name   │ ?status  │
├───┼─────────┼─────────┼──────────┤
│ 1 │ :a      │ "Alice" │ :Active  │
├───┼─────────┼─────────┼──────────┤
│ 2 │ :c      │ "Carol" │ :Active  │
├───┼─────────┼─────────┼──────────┤
│ 3 │ :b      │ "Bob"   │ :Waiting │
╰───┴─────────┴─────────┴──────────╯
```

The order of the rows can change between runs.

## Write the query in the command

The value of `-q` can also be the text of the query. For example, an `ASK` query gives `true` or `false`:

```sh
$ rudof query -q 'PREFIX : <http://example.org/> PREFIX schema: <http://schema.org/> ASK { :a schema:knows :b }' user.ttl
true
```

A `CONSTRUCT` query gives an RDF graph:

```sh
$ rudof query -q 'PREFIX : <http://example.org/> PREFIX schema: <http://schema.org/> CONSTRUCT { ?y :knownBy ?x } WHERE { ?x schema:knows ?y }' user.ttl
<http://example.org/d> <http://example.org/knownBy> <http://example.org/e> .
<http://example.org/c> <http://example.org/knownBy> <http://example.org/b> .
<http://example.org/b> <http://example.org/knownBy> <http://example.org/a> .
<http://example.org/a> <http://example.org/knownBy> <http://example.org/a> .
```

## Choose the output format

`-r` sets the format of the result. For `SELECT` queries, use `internal` (the default table), `csv`, `json` or `markdown`. For `CONSTRUCT` and `DESCRIBE` queries, use an RDF format such as `turtle` or `ntriples`.

```sh
$ rudof query -q user.sparql user.ttl -r markdown
╭───┬─────────┬─────────┬──────────╮
│   │ ?person │ ?name   │ ?status  │
├───┼─────────┼─────────┼──────────┤
│ 1 │ :c      │ "Carol" │ :Active  │
├───┼─────────┼─────────┼──────────┤
│ 2 │ :b      │ "Bob"   │ :Waiting │
├───┼─────────┼─────────┼──────────┤
│ 3 │ :a      │ "Alice" │ :Active  │
╰───┴─────────┴─────────┴──────────╯
```

## Query named graphs

With data in TriG, N-Quads or JSON-LD, a query can use `GRAPH`, `FROM` and `FROM NAMED`. See [Named graphs](../guides/named-graphs.md) for the file `courses.trig` and more examples:

```sh
$ rudof query -t trig courses.trig -q 'PREFIX : <http://example.org/> SELECT ?person { GRAPH :autumn2024 { ?person :enrolledIn ?course } }'
╭───┬─────────╮
│   │ ?person │
├───┼─────────┤
│ 1 │ :alice  │
╰───┴─────────╯
```

## Query SPARQL endpoints

A query can also get its data from a SPARQL endpoint. Give the endpoint with `-e`. For example, the file `wikidata.sparql` has this query:

```sparql
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wd: <http://www.wikidata.org/entity/>
select * where {
  ?person wdt:P31 wd:Q5 ;
          wdt:P19 ?birth_place ;
       rdfs:label ?label .
  ?birth_place rdfs:label ?birth_place_name
  Filter(Lang(?label)='en' && Lang(?birth_place_name)='en')
} limit 10
```

This command runs the query on Wikidata:

```sh
$ rudof query -q wikidata.sparql -e wikidata
╭────┬──────────────┬───────────────────┬───────────────────────┬─────────────╮
│    │ ?birth_place │ ?birth_place_name │ ?label                │ ?person     │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 1  │ wd:Q16       │ "Canada"@en       │ "Barry Pederson"@en   │ wd:Q358189  │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 2  │ wd:Q16       │ "Canada"@en       │ "Reuben Epp"@en       │ wd:Q360020  │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 3  │ wd:Q16       │ "Canada"@en       │ "Wendy McElroy"@en    │ wd:Q434376  │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 4  │ wd:Q16       │ "Canada"@en       │ "Terri Tatchell"@en   │ wd:Q435705  │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 5  │ wd:Q16       │ "Canada"@en       │ "John Ince"@en        │ wd:Q5822999 │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 6  │ wd:Q16       │ "Canada"@en       │ "Harry Strachan"@en   │ wd:Q5833843 │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 7  │ wd:Q16       │ "Canada"@en       │ "Howard M. Resh"@en   │ wd:Q5920263 │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 8  │ wd:Q16       │ "Canada"@en       │ "Hulda Crooks"@en     │ wd:Q5935600 │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 9  │ wd:Q16       │ "Canada"@en       │ "Huntly D. Millar"@en │ wd:Q5945697 │
├────┼──────────────┼───────────────────┼───────────────────────┼─────────────┤
│ 10 │ wd:Q16       │ "Canada"@en       │ "Graeme Manson"@en    │ wd:Q5975317 │
╰────┴──────────────┴───────────────────┴───────────────────────┴─────────────╯
```

## Registered endpoints
`-e` accepts a URL or a name. rudof registers [some endpoints](../references/config.md#rdfendpointsname) by default, for example `wikidata`, `dbpedia` and `uniprot`. The name is not case sensitive. To see the full list, with the endpoints of your configuration, run `rudof config`. In `rudof shell`, `endpoint <NAME>` activates one for the rest of the session. See [shell](./shell.md).

## Querying a property graph database with Cypher
`query` also runs Cypher queries against a connected LadybugDB database, with `--dialect cypher`. See [Querying with Cypher](./connect.md#querying-with-cypher).

## Options

```text
$ rudof query --help
Run SPARQL queries

Usage: rudof query [OPTIONS] [DATA]...

Arguments:
  [DATA]...


Options:
  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

  -b, --base <IRI>
          Base IRI (used to resolve relative IRIs in RDF data)

      --query-type <TYPE>
          Query type (SELECT, ASK, CONSTRUCT, DESCRIBE)

          [default: select]
          [possible values: select, construct, ask, describe]

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -q, --query <INPUT>
          Query to run (SPARQL by default, or Cypher with --dialect cypher). If omitted, shows the results of the last query run

      --dialect <DIALECT>
          Query dialect: sparql (default) | cypher

          Possible values:
          - sparql: SPARQL, run against the loaded RDF data or a SPARQL endpoint
          - cypher: Cypher, run against a LadybugDB database (see `rudof connect`)

          [default: sparql]

  -r, --result-format <FORMAT>
          Result query format

          [default: internal]
          [possible values: internal, turtle, ntriples, jsonld, json, rdfxml, csv, markdown, asciitable, trig, n3, nquads]

      --db <PATH>
          Path to the LadybugDB database directory. Only meaningful with `--dialect cypher`

      --connection <FILE>
          Connection details file written by `rudof connect` (default: .rudof-connection.toml). Only meaningful with `--dialect cypher`

      --read-only
          Open the database in read-only mode. Only meaningful with `--dialect cypher`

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

- [Query RDF 1.2 data](../guides/rdf12.md): triple terms and reifiers in SPARQL.
- [`rudof infer`](./infer.md): infer new triples with rules.
- [`rudof sparql`](./sparql.md): load and show a SPARQL query without running it
- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

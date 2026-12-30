# rudof infer

`rudof infer` applies SPARQL 1.2 RL rules or SHACL 1.2 inference rules to RDF data. It writes the triples that the rules infer. The output has only the inferred triples, not the triples of the data.

A rule set has rules of the form `RULE { head } WHERE { body }`. A rule adds the triples of its head for each solution of its body. Rules can be recursive. `rudof` applies them until they infer no new triples.

## Infer triples from local files

The file `family.ttl` has this data:

```turtle
prefix : <http://example.org/>

:alice :parent :bob .
:bob   :parent :carol .
```

The file `ancestors.srl` has two rules. The second rule is recursive.

```sparql
PREFIX : <http://example.org/>

RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
```

Give the rules with `-R` and the data as arguments:

```sh
rudof infer -R ancestors.srl family.ttl
@prefix : <http://example.org/> .
:bob :ancestor :carol .
:alice :ancestor :bob , :carol .
```

The output uses the prefixes of the data and of the rules. The order of the triples can change from one run to the next.

## SHACL 1.2 inference rules

A SHACL shapes graph can have [inference rules](https://www.w3.org/TR/shacl12-rules/). `--shapes` gives the shapes graph, and `rudof` runs its rules instead of SPARQL 1.2 RL rules. A shape rule runs once for each target node of the shapes that point to it with `sh:rule`. A global rule has no shape, and it runs once without a focus node.

The file `rectangles.ttl` has this data:

```turtle
prefix : <http://example.org/>

:r1 a :Rectangle ; :width 2 ; :height 3 .
:r2 a :Rectangle ; :width 4 ; :height 4 .
```

The file `rules.ttl` has two rules. The SPARQL rule computes the area of each rectangle. The triple rule types the rectangles with the same width and height as squares.

```turtle
prefix :   <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>

:RectangleShape a sh:NodeShape ;
  sh:targetClass :Rectangle ;
  sh:rule :AreaRule , :SquareRule .

:AreaRule a sh:SPARQLRule ;
  sh:construct """
    CONSTRUCT { $this <http://example.org/area> ?area }
    WHERE {
      $this <http://example.org/width> ?w ; <http://example.org/height> ?h .
      BIND (?w * ?h AS ?area)
    }
  """ .

:SquareRule a sh:TripleRule ;
  sh:condition [ sh:property [ sh:path :width ; sh:equals :height ] ] ;
  sh:predicate rdf:type ;
  sh:object :Square .

:Squares a sh:RuleSet ;
  sh:hasRule :SquareRule .
```

```sh
rudof infer --shapes rules.ttl rectangles.ttl
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:r1 :area 6 .
:r2 a :Square ;
	:area 16 .
```

`rudof` runs the rules in the order of their `sh:layer` and `sh:order`. It runs them again until they infer no new triples.

### Run a rule set

A rule set groups rules with `sh:hasRule`. `--rule-set` runs only the rules of a rule set. It takes an IRI or a prefixed name of the shapes graph. You can repeat it for more rule sets.

```sh
rudof infer --shapes rules.ttl --rule-set :Squares rectangles.ttl
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:r2 a :Square .
```

### Rules with SERVICE

The queries of the rules can use `SERVICE`. To reject it, set `allow_service = false` in the section `[shacl]` of `rudof.toml`. See [Queries to other endpoints](./shacl_validate.md#queries-to-other-endpoints).

### Rules before validation

If the shapes graph has `sh:entailment sh:RulesEntailment`, [`rudof shacl-validate`](./shacl_validate.md) runs the rules before the validation. The validation then sees the inferred triples too.

## Choose the output

`-r` selects the RDF format of the inferred triples. The default is Turtle.

```sh
rudof infer -R ancestors.srl -r ntriples family.ttl
<http://example.org/bob> <http://example.org/ancestor> <http://example.org/carol> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/bob> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> .
```

`-o` writes the triples to a file:

```sh
rudof infer -R ancestors.srl -o inferred.ttl family.ttl
```

`--result-endpoint` sends the triples to a SPARQL Update endpoint instead. `rudof` sends them in `INSERT DATA` requests of `--result-batch-size` triples each. The default batch size is 1000. When it ends, `rudof` reports how many triples it inserted.

## Data from other sources

The data options are the same as in [`rudof query`](./query.md). The data can come from files, URLs or the standard input. `-e` reads the data from a SPARQL endpoint.

## Use infer in the shell

In [`rudof shell`](./shell.md), `infer` uses the data loaded in the session. The rules stay loaded after the first `infer -R`. `reset rules` clears them.

```sh
rudof> data family.ttl
2 triple(s) loaded
rudof> infer -R ancestors.srl -r ntriples
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/bob> .
<http://example.org/bob> <http://example.org/ancestor> <http://example.org/carol> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> .
rudof> reset rules
Reset: rules.
rudof> infer
Error: Rules error: No rules loaded. Load a rule set first.
```

`infer --shacl` runs the SHACL rules of the shapes loaded in the session. `--rule-set` also uses these shapes.

```sh
rudof> data rectangles.ttl
6 triple(s) loaded
rudof> shacl -s rules.ttl
3 shape(s) loaded
rudof> infer --shacl -r ntriples
<http://example.org/r1> <http://example.org/area> "6"^^<http://www.w3.org/2001/XMLSchema#integer> .
<http://example.org/r2> <http://example.org/area> "16"^^<http://www.w3.org/2001/XMLSchema#integer> .
<http://example.org/r2> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Square> .
rudof> infer --rule-set :Squares -r ntriples
<http://example.org/r2> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Square> .
```

## Inference strategies

`--inference-strategy` selects how `rudof` computes the inferred triples. Every strategy gives the same triples. `naive` is the only strategy now, and it is the default. It applies all the rules again until they infer no new triples.

## Options

```text
$ rudof infer --help
Infer RDF triples from data with SPARQL 1.2 RL rules or SHACL 1.2 inference rules

Usage: rudof infer [OPTIONS] [DATA]...

Arguments:
  [DATA]...
          RDF data: files, URLs or - for stdin. If omitted, uses the data loaded in the session

Options:
  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

  -b, --base <IRI>
          Base IRI (used to resolve relative IRIs in RDF data)

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -R, --rules <INPUT>
          SPARQL 1.2 RL rules: FILE, URL or - for stdin. If omitted, reuses the rules loaded in the session

      --rules-format <FORMAT>
          Rules format

          [default: srl]
          [possible values: srl]

      --rules-base <IRI>
          Base IRI for the relative IRIs of the rules, default = the location of the rules

      --shacl
          Run the SHACL 1.2 inference rules of the shapes loaded in the session. --shapes and --rule-set imply it

  -s, --shapes <INPUT>
          SHACL shapes graph with SHACL 1.2 inference rules: FILE, URL or - for stdin. Runs its rules instead of SPARQL 1.2 RL rules

  -f, --shapes-format <FORMAT>
          Shapes graph format

          [default: turtle]
          [possible values: internal, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, json, plantuml, svg, png, html]

      --rule-set <IRI>
          Run only the SHACL rules of this rule set: an IRI or a prefixed name. Repeat it for more rule sets. Without --shapes, uses the shapes loaded in the session

      --inference-strategy <STRATEGY>
          How the inferred triples are computed. All strategies give the same triples

          [default: naive]
          [possible values: naive]

  -r, --result-format <FORMAT>
          RDF format of the inferred triples, written to the output file or the terminal

          [default: turtle]
          [possible values: turtle, ntriples, jsonld, rdfxml, trig, n3, nquads]

      --result-endpoint <URL>
          Send the inferred triples to this SPARQL Update endpoint instead of writing them

      --result-batch-size <N>
          Triples per INSERT DATA request to --result-endpoint. Blank nodes do not span requests

          [default: 1000]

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

- [`rudof query`](./query.md): run a SPARQL query on the same data.
- [`rudof data`](./data.md): load and convert RDF data.
- [`rudof shell`](./shell.md): keep the data, the rules and the shapes loaded between commands.
- [`rudof mcp`](./mcp.md): the `infer_rdf` tool infers triples from an MCP client.
- [`rudof shacl-validate`](./shacl_validate.md): validate with SHACL shapes, after the rules of `sh:entailment`.
- [SPARQL 1.2 RL](https://www.w3.org/TR/sparql12-rl/): the rule language.
- [SHACL 1.2 Inference Rules](https://www.w3.org/TR/shacl12-rules/): the SHACL rules.

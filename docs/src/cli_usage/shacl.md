# rudof shacl

`rudof shacl` reads SHACL shapes and shows them, converts them to other formats, and shows how rudof classifies recursive shapes. [SHACL](https://www.w3.org/TR/shacl/) is the W3C Recommendation for the validation of RDF data.

## Show the shapes

The file [`simple_shacl.ttl`](https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple_shacl.ttl) has these shapes:

```turtle
@prefix :       <http://example.org/> .
@prefix sh:     <http://www.w3.org/ns/shacl#> .
@prefix xsd:    <http://www.w3.org/2001/XMLSchema#> .

:Person a sh:NodeShape;
   sh:closed true ;
   sh:property [
    sh:path     :name ;
    sh:minCount 1;
    sh:maxCount 1;
    sh:datatype xsd:string ;
  ] ;
  sh:property [
   sh:path     :birthDate ;
   sh:maxCount 1;
   sh:datatype xsd:date ;
  ] ;
  sh:property [
   sh:path     :enrolledIn ;
   sh:node    :Course ;
  ] .
:Course a sh:NodeShape;
   sh:closed true ;
   sh:property [
    sh:path     :name ;
    sh:minCount 1;
    sh:maxCount 1;
    sh:datatype xsd:string ;
  ] .
```

You can download the file:

```sh
curl -o simple_shacl.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple_shacl.ttl
```

This command shows the shapes as Turtle:

```sh
rudof shacl -s simple_shacl.ttl
```

## Convert to another format

`-r` sets the output format, for example `ntriples`, `rdfxml` or `jsonld`. This command converts the shapes to RDF/XML and writes them to a file:

```sh
rudof shacl -s simple_shacl.ttl -r rdfxml -o output.rdf
```

To convert the shapes to ShEx, DCTAP or other languages, use [`rudof convert`](./convert.md).

## Find the recursive shapes

A shape is recursive if it refers to itself, directly or through other shapes. For example, this is `recursive-shapes.ttl`. Each value of `:knows` must also be a `:Person`:

```turtle
prefix :    <http://example.org/>
prefix sh:  <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :PersonName , :PersonKnows .

:PersonName sh:path :name ;
  sh:datatype xsd:string ;
  sh:minCount 1 .

:PersonKnows sh:path :knows ;
  sh:node :Person .
```

`-r internal` shows how rudof reads the shapes. At the end, it lists the recursive shapes:

```sh
$ rudof shacl -s recursive-shapes.ttl -r internal
...
Dependency graph: Dependency Graph:
  0 --[+]--> 1
  0 --[+]--> 2
  2 --[+]--> 0

Recursive shapes:
  http://example.org/Person: positive recursive
  http://example.org/PersonKnows: positive recursive
```

rudof has three classes of recursive shapes:

- Positive recursive: the cycle uses only monotonic constraints (`sh:and`, `sh:or`, `sh:node`, `sh:property` and others). It works with `lfp` and `gfp`.
- Stratified recursive: the cycle also has a negating constraint (`sh:not`, `sh:xone` and others), but it points to a shape outside any recursion. rudof can resolve that shape on its own. It works with `lfp` and `gfp`.
- Non-stratified recursive: a negating constraint in the cycle points back into a recursive shape, its own or another. There is no safe order to resolve it. rudof always rejects such a schema when it loads `-s`/`--shapes`.

The list does not have the shapes outside cycles. If the schema has no recursion, the list is `none`. See [Recursive shapes](./shacl_validate.md#recursive-shapes) for the full explanation, and for the choice between `lfp` and `gfp` with `--recursion-semantics`.

## Shapes visualization

`shacl` can draw a shapes graph as a class diagram, in the same way as [`shex`](./shex.md) draws a ShEx schema. Set `--result-shapes-format` to `plantuml`, `svg`, `png` or `html`. The engines are the same as for RDF data. See [data: RDF visualization](./data.md#rdf-visualization).

Each shape is a box with the name of the shape at the top. The targets and the node constraints come next, such as `targetClass=schema:Person` or `closed=true`. Below a line, each property shape has a line with its path, its values and its cardinality. The cardinalities are the same as in the diagrams of ShEx schemas: `?`, `*`, `+`, `{m}` or `m-n`. A property shape without a cardinality has `*`, and exactly one has no mark.

Some constraints are arrows:

- A `sh:node` in a property shape is an arrow to the box of the shape, with the path as its label.
- A `sh:node` in a node shape is an arrow with a hollow head.
- A `sh:qualifiedValueShape` is an arrow with the qualified cardinality.
- `sh:or`, `sh:and`, `sh:xone` and `sh:not` are small boxes with an arrow to each shape. If each shape only has a datatype, a class or a node kind, they stay in the line, as in `xsd:string OR rdf:langString`.

```sh
rudof shacl -s examples/shacl/person_shapes.ttl -r svg -o person_shapes.svg
```

![A SHACL shapes graph](../assets/img/shacl.svg)

The `html` result format writes an interactive web page. `--viz-engine` selects the library that draws it:

```sh
rudof shacl -s examples/shacl/person_shapes.ttl -r html --viz-engine cytoscape -o person_shapes.html
```

The `[shacl.visualization]` section of the configuration file changes the colors of the boxes. See [`[shacl.visualization]`](../references/config.md#shaclvisualization).

## Options

```text
$ rudof shacl --help
Show information about SHACL shapes

Usage: rudof shacl [OPTIONS] [DATA]...

Arguments:
  [DATA]...


Options:
  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -s, --shapes <INPUT>
          Shapes graph: File, URI or - for stdin, if not set, it assumes the shapes come from the data

  -f, --shapes-format <FORMAT>
          Shapes file format

          [default: turtle]
          [possible values: internal, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, json, plantuml, svg, png, html]

      --base-data <IRI>
          Base RDF Data (used to resolve relative IRIs in RDF data)

      --base-shapes <IRI>
          Base RDF Data (used to resolve relative IRIs in Shapes)

  -r, --result-shapes-format <FORMAT>
          Result shapes format

          [default: turtle]
          [possible values: internal, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, json, plantuml, svg, png, html]

      --viz-engine <ENGINE>
          Visualization engine: plantuml or graphviz for svg and png, d3, cytoscape or jointjs for html [default: plantuml for svg and png, d3 for html]

          [possible values: plantuml, graphviz, d3, cytoscape, jointjs]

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

- [`rudof shacl-validate`](./shacl_validate.md): validate data with the shapes.
- [`rudof convert`](./convert.md): convert the shapes to other languages.
- [SHACL 1.2 Core](../guides/shacl12-core.md): the new constraints and targets.
- [SHACL for RDF 1.2](../guides/shacl-rdf12.md): reifiers, triple terms and base directions.
- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

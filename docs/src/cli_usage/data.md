# rudof data

`rudof data` reads RDF data from one or more files. It shows the data, converts it to other formats, merges it and draws it.

## Show an RDF file

For example, the file `simple.ttl` has this data:

```turtle
@prefix : <http://example.org/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

:a :name       "Alice" ;
   :birthdate  "1990-05-02"^^xsd:date ;
   :enrolledIn :cs101 ;
   :knows      :b, :c .

:b :name "Bob", "Robert";
   :knows :c, :a .

:c :name "Charlie" ;
   :knows :a, :b .

:cs101 :name "Computer Science" ;
       :homePage <http://cs.example.org> .
```

This command reads the file and shows its contents. If the file has a syntax error, rudof reports it:

```sh
$ rudof data simple.ttl
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix : <http://example.org/> .
:cs101 :name "Computer Science" ;
	:homePage <http://cs.example.org> .
:b :knows :c , :a ;
	:name "Robert" , "Bob" .
:c :knows :b , :a ;
	:name "Charlie" .
:a :knows :b , :c ;
	:birthdate "1990-05-02"^^xsd:date ;
	:name "Alice" ;
	:enrolledIn :cs101 .
```

The order of the triples can change between runs.

## Convert between RDF formats

The `-r` option sets the output format, for example `rdfxml`, `ntriples`, `jsonld` or `trig`:

```sh
$ rudof data -r ntriples simple.ttl
<http://example.org/b> <http://example.org/knows> <http://example.org/c> .
<http://example.org/b> <http://example.org/knows> <http://example.org/a> .
<http://example.org/b> <http://example.org/name> "Robert" .
<http://example.org/b> <http://example.org/name> "Bob" .
...
```

If the input is not Turtle, set its format with `-t`. For example, these commands write the data as RDF/XML and read it again:

```sh
rudof data -r rdfxml simple.ttl -o simple.rdf
rudof data -t rdfxml simple.rdf
```

The formats `svg`, `png`, `plantuml` and `html` draw the graph. See [RDF visualization](#rdf-visualization).

## Named graphs

TriG, N-Quads and JSON-LD documents can have named graphs. rudof keeps them, and writes them with `-r trig`, `nquads` or `jsonld`:

```sh
rudof data -t trig courses.trig -r nquads
```

The other RDF formats have no named graphs. With them, the output has only the default graph, and rudof shows a warning.

The visual formats draw each named graph as a figure around its triples:

```sh
rudof data -t trig courses.trig -r svg -o named_graphs.svg
```

See [Named graphs](../guides/named-graphs.md).

## Read data from a URL

The data can also be a URL:

```sh
rudof data https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple.ttl
```

## Data embedded in HTML
Web pages can embed RDF data with [microdata](https://html.spec.whatwg.org/multipage/microdata.html), with [RDFa](https://www.w3.org/TR/rdfa-primer/) and with JSON-LD `<script>` elements.
With `--data-format html`, rudof reads an HTML page and extracts the RDF of its microdata, its RDFa and its JSON-LD.
The conversion of microdata follows the W3C [Microdata to RDF](https://w3c.github.io/microdata-rdf/) specification.
The conversion of RDFa follows [RDFa Core 1.1](https://www.w3.org/TR/rdfa-core/) and [HTML+RDFa 1.1](https://www.w3.org/TR/rdfa-in-html/).
The extraction of JSON-LD follows the [HTML content algorithms](https://www.w3.org/TR/json-ld11-api/#html-content-algorithms) of JSON-LD 1.1.
rudof reads all the `<script>` elements with the type `application/ld+json`.

The file `people.html` contains this page:

```html
<!DOCTYPE html>
<html lang="en">
<body>
  <div itemscope itemid="#alice" itemtype="http://schema.org/Person">
    <span itemprop="name">Alice</span>
    <data itemprop="age" value="23">twenty-three</data>
  </div>
  <div itemscope itemid="#bob" itemtype="http://schema.org/Person">
    <span itemprop="name">Bob</span>
    <span itemprop="age">unknown</span>
  </div>
</body>
</html>
```

The following command shows the RDF of the page:

```sh
rudof data --data-format html --base http://example.org/people people.html
```

The output is similar to this:

```turtle
<http://example.org/people#bob> <http://schema.org/name> "Bob"@en ;
	<http://schema.org/age> "unknown"@en ;
	a <http://schema.org/Person> .
<http://example.org/people#alice> <http://schema.org/name> "Alice"@en ;
	<http://schema.org/age> 23 ;
	a <http://schema.org/Person> .
```

The base IRI resolves the relative URLs of the page, such as `itemid="#alice"`.
Without `--base`, rudof uses the base IRI of the configuration, or the current directory.

The extracted data is ordinary RDF data.
Every command that reads data accepts `--data-format html`, for example `shex-validate`, `shacl-validate`, `query` and `node`.
You can also merge HTML data with data in other formats.
For example, this command validates Bob against a ShEx schema:

```sh
rudof shex-validate --data-format html --base-data http://example.org/people -s people.shex -n "http://example.org/people#bob" -l "http://example.org/Person" people.html
```

The age of Bob is the string `"unknown"`, so the validation fails:

```text
<http://example.org/people#bob>@:Person FAIL
  <http://example.org/people#bob> does not conform to :Person: property schema:age: Datatype error: found rdf:langString, expected xsd:integer, lexical form "unknown"@en (at @:Person~schema:age)
```

### Microdata, RDFa, JSON-LD or any

By default, rudof reads the microdata, the RDFa and the JSON-LD of a page, and merges them in one graph.
The `--html-extract` option selects the RDF to read: `microdata`, `rdfa`, `jsonld` or `any`.

The file `people_mixed.html` has Alice in microdata, Bob in RDFa and Carol in JSON-LD:

```html
<!DOCTYPE html>
<html>
<head>
  <script type="application/ld+json">
  {"@id": "#carol", "@type": "http://schema.org/Person", "http://schema.org/name": "Carol"}
  </script>
</head>
<body>
  <div itemscope itemid="#alice" itemtype="http://schema.org/Person">
    <span itemprop="name">Alice</span>
  </div>
  <div resource="#bob" typeof="http://schema.org/Person">
    <span property="http://schema.org/name">Bob</span>
  </div>
</body>
</html>
```

This command reads only the JSON-LD of the page:

```sh
rudof data --data-format html --html-extract jsonld --base http://example.org/people -r ntriples people_mixed.html
```

The output has only Carol:

```text
<http://example.org/people#carol> <http://schema.org/name> "Carol" .
<http://example.org/people#carol> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://schema.org/Person> .
```

Without `--html-extract`, the output has Alice, Bob and Carol.
To change the default, set `html_extraction` in the `[rdf]` section of the configuration.
See [Configuration](../references/config.md).

## Merging RDF data
`data` can read several RDF files. It merges them and writes one graph:

```sh
rudof data user.ttl simple.ttl -r rdfxml -o output.rdf
```

A blank node label, such as `_:b`, names a node only inside its file. If two files have the same label, rudof keeps two different nodes. One of them gets a new label.

In [`rudof shell`](./shell.md), a second `data FILE` replaces the loaded data. Add `--merge` to merge it. See [Loading data again](./shell.md#loading-data-again-replace-or-merge).

## Reader mode
`--reader-mode` sets how strict the parser is. All the commands that read RDF data have this option.

In `strict` mode, the default, rudof checks every term. The first error stops the command. For example, the literal in `langstring.ttl` has no language tag:

```sh
$ cat langstring.ttl
@prefix ex: <http://example.org/> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
ex:a ex:b "x"^^rdf:langString .

$ rudof data langstring.ttl
Error: ... Parser error at line 3 between columns 16 and 30: The datatype of a literal without a language tag must not be rdf:langString
```

In `lax` mode, rudof does not do these checks, so it reads the data faster. It skips the parts that it cannot read, and it reads the rest:

```sh
rudof data --reader-mode lax langstring.ttl
```

## RDF visualization
`data` can draw RDF graphs. Set `--result-format` to a visual format, such as `svg` or `png`.

The default engine is PlantUML. It needs the PlantUML JAR file, with its path in the `PLANTUML` environment variable. See [Prerequisites](./convert.md#prerequisites) for the setup:

```sh
rudof data examples/simple.ttl -r svg -o file.svg
```

The `plantuml` format writes the text of the diagram. It needs no external tool:

```sh
rudof data examples/simple.ttl -r plantuml -o file.plantuml
```

To draw with Graphviz, use `--viz-engine graphviz`. It needs the `dot` command on the `PATH`:

```sh
rudof data examples/simple.ttl -r svg --viz-engine graphviz -o file.svg
```

The `html` result format writes an interactive web page. You can drag the nodes of the graph with the mouse. It needs no external tool:

```sh
rudof data examples/simple.ttl -r html -o graph.html
```

The default library is D3. `--viz-engine cytoscape` and `--viz-engine jointjs` select Cytoscape.js and JointJS. See [convert: Interactive diagrams](./convert.md#interactive-diagrams).

```sh
rudof data examples/simple.ttl -r html --viz-engine jointjs -o graph_jointjs.html
```

### Numbers and booleans

A number has no datatype in the diagram, for example `1984`. To draw `"1984"^^xsd:integer` instead, set `short_literals = false` in `[rdf.visualization]`. See [Short literals](../references/config.md#short-literals).

### Predicates as nodes

By default, a predicate is the label of an arrow. If a predicate also has its own triples, the diagram does not join them. The option `--predicate-nodes` draws predicates as nodes without a border.

The file `examples/edges_nodes.ttl` uses `:employer` as a predicate, and also describes it:

```turtle
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>

:timbl :name "Tim Berners-Lee" ;
   :employer :CERN .

:employer rdfs:domain :Person ;
          rdfs:range  :Company .

rdfs:domain a rdf:Property .
rdfs:range a rdf:Property .
```

With the value `all`, every predicate is a node. A line goes from the subject to the predicate, and an arrow goes from the predicate to the object:

```sh
rudof data examples/edges_nodes.ttl -r svg --predicate-nodes all -o predicate_nodes_all.svg
```

![All the predicates as nodes](../assets/img/predicate_nodes_all.svg)

In a large graph, most of the lines go through common predicates such as `rdf:type`. With the value `described`, a predicate is a node only if it is also the subject or the object of a triple. The other predicates are labels:

```sh
rudof data examples/edges_nodes.ttl -r svg --predicate-nodes described -o predicate_nodes_described.svg
```

![Only the described predicates as nodes](../assets/img/predicate_nodes_described.svg)

If several triples share a predicate node, the diagram does not show which subject goes with which object. For this reason, the default is `none`, which draws the predicates as labels.

To use the same value in all your diagrams, set the key `predicate_nodes` in the configuration file. The file `examples/config/predicate_nodes_described.toml` has this key:

```toml
[rdf.visualization]
predicate_nodes = "described"
```

The option goes before the key. See [Predicate nodes](../references/config.md#predicate-nodes) for the details.

### Triple terms

[RDF 1.2](../guides/rdf12.md) explains what a triple term and a reifier are.

rudof draws each triple term as one box. The box contains the subject, an arrow with the predicate, and the object. A reifier is a small shape on the border of its triple term.

The file `examples/rdf12/triple_terms.ttl` has an asserted triple term with an annotation, and a non-asserted triple term:

```turtle
prefix : <http://example.org/>
prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>

:timbl rdfs:label "Tim Berners Lee" ;
       :employer :CERN {| :start "1984" ; :end "1994" |} .
<< :timbl :worksWith :vint >> :since "1990" .
```

```sh
rudof data examples/rdf12/triple_terms.ttl -r svg -o triple_terms.svg
```

![Triple terms drawn as boxes](../assets/img/triple_terms.svg)

The asserted triple term has a solid blue box. The non-asserted triple term has a dashed gray box. rudof draws `:timbl` once. PlantUML cannot draw two boxes around one node, so the second triple term is a small box between `:timbl` and `:vint`.

`{| :start "1984" ; :end "1994" |}` and `<< :timbl :worksWith :vint >>` each create a reifier. The arrows `:start`, `:end` and `:since` start at the reifiers.

In an HTML page, the two boxes overlap at `:timbl`. You can drag a box with its subject and object. See [Embedded triple terms](../references/config.md#embedded-triple-terms) to change the styles.

```sh
rudof data examples/rdf12/triple_terms.ttl -r html -o triple_terms.html
```

#### Several reifiers

A triple term can have several reifiers. For example, `examples/rdf12/annotations.ttl` has two periods for the same `:employer` triple:

```turtle
prefix : <http://example.org/>

:timbl :name "Tim Berners-Lee" ;
       :employer :CERN {| :start 1984 ; :end 1994 |}
                       {| :start 1980 ; :end 1980 |} .
```

```sh
rudof data examples/rdf12/annotations.ttl -r svg -o attached_reifiers.svg
```

![Two reifiers on the border of their triple term](../assets/img/attached_reifiers.svg)

PlantUML draws the reifiers as squares. The other engines draw hexagons:

```sh
rudof data examples/rdf12/annotations.ttl -r svg --viz-engine graphviz -o attached_reifiers_graphviz.svg
```

![The same reifiers as hexagons](../assets/img/attached_reifiers_graphviz.svg)

See [Attached reifiers](../references/config.md#attached-reifiers) to change the shape and the colors.

#### Other styles

If you set `merge_reifiers = true`, rudof does not draw the reifiers. Their arrows start at the triple term. The file `examples/rdf12/merge_reifiers.toml` has this key:

```toml
[rdf.visualization]
merge_reifiers = true
```

```sh
rudof data examples/rdf12/triple_terms.ttl -r svg -c examples/rdf12/merge_reifiers.toml -o merged_reifiers.svg
```

![Reifiers drawn as their triple terms](../assets/img/merged_reifiers.svg)

`:start` and `:end` start at the box of the `:employer` triple term. `:since` starts at the small box of the `:worksWith` triple term. rudof cannot merge several reifiers of one triple term. See [Merged reifiers](../references/config.md#merged-reifiers) for the conditions.

If you set `embed_triple_terms = false`, a triple term is a small node with three arrows to its subject, predicate and object. A reifier is a node with an `rdf:reifies` arrow to the triple term. The file `examples/rdf12/separate_triple_terms.toml` has this key:

```toml
[rdf.visualization]
embed_triple_terms = false
```

```sh
rudof data examples/rdf12/triple_terms.ttl -r svg -c examples/rdf12/separate_triple_terms.toml -o separate_triple_terms.svg
```

## Property graph visualization

`data` can also draw property graphs. Read the graph with `--data-format pg` and set `--result-format` to `plantuml`, `svg`, `png` or `html`. The engines are the same as for RDF graphs.

Each node and each edge is a box, like a UML class. The top of the box has the identifier and the labels. Below a line, each key of the record has a line with its values, separated by commas. Node boxes are blue. Edge boxes are red, between the source and the target of the edge.

The file `examples/property_graphs/timbl.pg` has four nodes and four edges:

```text
(n1 {Person} [ name: "Tim Berners-Lee", birthDate: 1955 ])
(n2 {City, Metropolis} [ name: "London" ])
(n3 {Country} [ name: "UK" ])
(n4 {Organization} [ name: "CERN" ])

(n1) - (r1 {birthPlace}) -> (n2)
(n2) - (r2 {country}) -> (n3)
(n1) - (r3 {employer} [ start: 1980, end: 1980 ]) -> (n4)
(n1) - (r4 {employer} [ start: 1984, end: 1994 ]) -> (n4)
```

```sh
rudof data examples/property_graphs/timbl.pg --data-format pg -r svg -o property_graph.svg
```

![A property graph](../assets/img/property_graph.svg)

The `html` result format writes an interactive web page:

```sh
rudof data examples/property_graphs/timbl.pg --data-format pg -r html -o property_graph.html
```

The `[pg.visualization]` section of the configuration file changes the colors of the boxes, and can hide the identifiers. See [`[pg.visualization]`](../references/config.md#pgvisualization).

## RDF Config file
`--config-file` (`-c` in short form) passes a [TOML](https://toml.io/) configuration file, including the `[rdf]` section (base IRI, registered SPARQL endpoints). See [Configuration](../general/configuration.md) and [config](./config.md).

## Options

```text
$ rudof data --help
Show information about RDF data

Usage: rudof data [OPTIONS] [DATA]...

Arguments:
  [DATA]...


Options:
  -p, --prefix <PREFIX-SOURCE>
          Prefix source (can be a string, a path or an URL)

  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

  -b, --base <IRI>
          Base IRI

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -r, --result-format <FORMAT>
          Output result format

          [default: turtle]
          [possible values: turtle, ntriples, jsonld, rdfxml, trig, n3, nquads, compact, json, plantuml, svg, png, html]

      --viz-engine <ENGINE>
          Visualization engine: plantuml or graphviz for svg and png, d3, cytoscape or jointjs for html [default: plantuml for svg and png, d3 for html]

          [possible values: plantuml, graphviz, d3, cytoscape, jointjs]

      --predicate-nodes <PREDICATES>
          Predicates that are nodes in the diagrams of RDF graphs: none, all, or described (only the predicates that are also a subject or an object) [default: the config, else none]

          [possible values: none, all, described]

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

- [`rudof node`](./node.md): show one node of the graph.
- [`rudof query`](./query.md): query the data with SPARQL.
- [`rudof compare`](./compare.md#comparing-rdf-data): compare two RDF graphs.
- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

# Configuration file

This page lists every key of `rudof.toml`, the file that [`--config-file`/`-c` and the configuration discovery](../general/configuration.md) read. The [Configuration](../general/configuration.md) page explains how rudof finds and merges configuration files. This page documents what you can set.

`rudof config` prints the effective configuration as plain TOML: the defaults merged with the files that rudof found. It is a good starting template, but it has no comments, because the TOML output does not carry the Rust doc comments. This page describes each key.

## Top-level keys

Source: [`rudof_lib/src/config/rudof.rs`](https://github.com/rudof-project/rudof/blob/master/rudof_lib/src/config/rudof.rs), [`rudof_lib/src/config/common.rs`](https://github.com/rudof-project/rudof/blob/master/rudof_lib/src/config/common.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `version` | string (semver) | current `rudof` version | rudof sets it automatically. A loaded file without `version` only logs a warning. A different major version is an error. You do not normally set this key. |
| `base_iri` | IRI string | unset | The default base IRI to resolve relative IRIs. Sections without their own base IRI use it. See [Base IRI propagation](#base-iri-propagation). |
| `auto_base` | boolean | `false` | If `true` and no `base_iri` is set, rudof uses `http://base` as the base. Otherwise, relative IRIs stay unresolved. |

Every other key is a `[table]` for one subsystem, listed below.

### Base IRI propagation

After loading, `RudofConfig` resolves cross-section values (`RudofConfig::resolve()`):

- If `[rdf]`, `[shex]` or `[service]` has no `base_iri`, it gets the top-level `base_iri`. With `auto_base = true` and no top-level `base_iri`, it gets `http://base`.
- `[tap2shex]` always has its own `base_iri`. Its default value is `http://default/`.
- Some sections contain a copy of another section in the Rust structs:
  - `[shex_validator]` contains copies of `[rdf]` and `[shex]`.
  - `[shacl]` contains a copy of `[rdf]`.
  - `[tap2shex]` contains a copy of `[tap]`.
  - `[shex2uml]`, `[shex2html]` and `[shex2sparql]` contain a copy of `[shex]`.

  rudof always replaces these copies with the real top-level section, so a value set in a copy has no effect. The tables below do not list them.

> There is no `[pgschema]` table. CLI options and the `rudof_lib` API control the PG-Schema loading, not `rudof.toml`.

## `[logging]` — diagnostic output

Source: [`rudof_lib/src/config/logging.rs`](https://github.com/rudof-project/rudof/blob/master/rudof_lib/src/config/logging.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `level` | string | `""` (unset) | The filter for the diagnostic output of rudof: progress, retries and warnings. Command results always go to stdout or `--output-file`. If unset, rudof uses the `RUST_LOG` environment variable. If that is also unset, the level is `"info"`. |

`level` accepts a bare level name (`"error"`, `"warn"`, `"info"`, `"debug"` or `"trace"`) or a full [`tracing_subscriber::EnvFilter`](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html) directive, such as `"rudof_rdf=debug,info"`.

A bare level applies to the rudof crates only. Other crates, such as the HTTP and TLS libraries and the line editor of the shell, stay at `warn`. Because of this, `debug` and `trace` show the messages of rudof, without the tracing of every keystroke and of every dependency.

To see the logs of a dependency, write a filter with `=` or `,`, for example `"debug,reqwest=trace"`. rudof passes such a filter to `EnvFilter` exactly as written.

```toml
[logging]
level = "debug"
```

Inside the [shell](../cli_usage/shell.md), this can also be changed for the rest of the
session without restarting:

```
rudof> config set logging.level debug
logging.level = debug
```

If `RUST_LOG` is set, it has priority over `logging.level` at startup. Both use the same bare-level rule. rudof reads `RUST_LOG` only once, at startup. To change the filter in a running shell, use `config set logging.level`.

## `[rdf]` — RDF data

Source: [`rudof_rdf/src/rdf_core/rdf_data_config.rs`](https://github.com/rudof-project/rudof/blob/master/rudof_rdf/src/rdf_core/rdf_data_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `base_iri` | IRI string | unset | Base IRI to resolve relative IRIs in RDF data. If unset (and `auto_base` is off), relative IRIs are an error. |
| `local_base` | boolean | `true` | Automatically use the local file/URI being read as the base IRI. |
| `html_extraction` | `"microdata"` \| `"rdfa"` \| `"jsonld"` \| `"any"` | `"any"` | The kinds of RDF that rudof reads from HTML data. With `"any"`, rudof merges the RDF of the microdata, the RDFa and the JSON-LD `<script>` elements of the page. The `--html-extract` option overrides this key. |
| `pretty_json` | boolean | `true` | Indent `json`/`jsonld` result-format output instead of emitting it as compact single-line JSON. |
| `colorize_json` | boolean | `false` | Style `json`/`jsonld` output with ANSI colors (keys, strings, numbers, ...). Only takes effect when `pretty_json` is also `true`, and only on a real terminal (auto-disabled when output is redirected or piped). |
| `endpoints` | table of tables | [six endpoints](#rdfendpointsname) | Named SPARQL endpoints. See [`[rdf.endpoints.<name>]`](#rdfendpointsname). |
| `min_request_interval_ms` | integer, optional | unset | The default minimum interval, in milliseconds, between two requests to a SPARQL endpoint. It applies to endpoints without their own `min_request_interval_ms`, also to endpoints given by URL. If unset, rudof waits 1100 ms between requests to a remote host, and does not wait for a loopback host (`localhost`, `127.0.0.1`, `[::1]`). See [Request rate limiting](#request-rate-limiting). |
| `max_concurrent_requests` | integer, optional | unset (1) | The default maximum number of simultaneous requests to an endpoint. It applies when rudof has several independent requests to send, for example when it prefetches the nodes of a shapemap. See [Batching and concurrent requests](#batching-and-concurrent-requests). |
| `max_nodes_per_query` | integer, optional | unset (20) | The default maximum number of nodes in one SPARQL query when rudof prefetches the arcs of the nodes of a shapemap. `1` turns off batching. See [Batching and concurrent requests](#batching-and-concurrent-requests). |
| `visualization` | table | see [`[rdf.visualization]`](#rdfvisualization) | Styling for RDF graph visualizations (`svg`/`png`/`plantuml` output). |
| `qlever` | table, optional | unset | The configuration of the QLever Docker backend. See [`[rdf.qlever]`](#rdfqlever). It needs the `qlever` Cargo feature, and it is not available on WebAssembly. |

### `[rdf.endpoints.<name>]`

Each key under `endpoints` is one registered endpoint. The registered name is the `name` field of the endpoint. The `<name>` in the table header is only its position in the TOML tree. Give both the same value, although rudof does not enforce it.

`-e NAME`, `--endpoint NAME` and the `endpoint NAME` shell command compare `NAME` with `name` without case sensitivity: `wikidata`, `Wikidata` and `WikiData` select the same endpoint. You can change the default endpoints or add more.

rudof registers these endpoints by default:

| Name | Data |
|---|---|
| `Wikidata` | Wikidata, with its official query service |
| `Wikidata_qlever` | Wikidata, on a public QLever server |
| `DBpedia` | DBpedia |
| `UniProt` | UniProt |
| `mardi` | The [MaRDI portal](https://portal.mardi4nfdi.de/) |
| `togoid` | TogoID, on the [RDF portal](https://rdfportal.org/) |

Each endpoint has these keys:

| Key | Type | Default | Description |
|---|---|---|---|
| `name` | string | *(required)* | The display name of the endpoint. `-e`, `--endpoint` and the `endpoint` shell command match it without case sensitivity. |
| `query_url` | IRI string | *(required)* | URL of the SPARQL query endpoint. |
| `update_url` | IRI string, optional | unset | The URL for SPARQL Update requests, for a server with the update service at a different path. If unset, updates go to `query_url`. |
| `prefixmap` | table (`alias = "iri"`) | empty | Prefixes to abbreviate IRIs in this endpoint's query results. |
| `min_request_interval_ms` | integer, optional | unset | Minimum interval, in milliseconds, between two requests sent to this endpoint. Overrides `[rdf] min_request_interval_ms`. See [Request rate limiting](#request-rate-limiting). |
| `max_concurrent_requests` | integer, optional | unset | Overrides `[rdf] max_concurrent_requests` for this endpoint. |
| `max_nodes_per_query` | integer, optional | unset | Overrides `[rdf] max_nodes_per_query` for this endpoint. |

```toml
[rdf.endpoints.Wikidata]
name = "Wikidata"
query_url = "https://query.wikidata.org/sparql"

[rdf.endpoints.Wikidata.prefixmap]
wd = "http://www.wikidata.org/entity/"
wdt = "http://www.wikidata.org/prop/direct/"
```

The default endpoints use the same format, as standalone files in [`rudof_rdf/endpoints/`](https://github.com/rudof-project/rudof/tree/master/rudof_rdf/endpoints). Each file has `name`, `query_url` and `[prefixmap]`, without the `[rdf.endpoints.<name>]` wrapper. rudof embeds them at compile time.

rudof registers every `*.toml` file in that folder automatically. To add or change a default endpoint, add or edit a file there and open a pull request. No Rust code change is necessary.

rudof can also load the same file format at runtime. `RdfDataConfig::load_endpoint_description(path)` registers an endpoint from such a file, under its `name` field. The `endpoint FILE.toml` shell command uses it. See [shell](../cli_usage/shell.md#registering-a-new-endpoint-from-a-file).

#### Request rate limiting

To stay within the usage policies of public endpoints, rudof waits a minimum interval between
two requests sent to the same endpoint. The interval is, from highest to lowest priority:

1. The `--min-request-interval MS` CLI option, the `min_request_interval_ms` argument of `read_data` in Python, or the `minRequestIntervalMs` option of `useEndpoint` in WebAssembly.
2. The `min_request_interval_ms` of the endpoint.
3. `[rdf] min_request_interval_ms`.
4. 1100 ms for a remote host, 0 for a loopback one (`localhost`, `127.0.0.1`, `[::1]`).

The built-in public endpoints (Wikidata, DBpedia, UniProt and others) all set `min_request_interval_ms = 1100`. If you lower `[rdf] min_request_interval_ms`, your own endpoints get faster and the public endpoints keep their limit. `0` turns off the wait.

A `429 Too Many Requests` response always raises the interval for the rest of the run. The new interval is at least 1100 ms, and it grows by 50% for each new 429, up to 10 s. rudof sends the request again after the `Retry-After` time of the server.

```toml
[rdf]
min_request_interval_ms = 0   # e.g. for a local or institutional endpoint you control

[rdf.endpoints.MyStore]
name = "MyStore"
query_url = "https://sparql.example.org/sparql"
min_request_interval_ms = 50
```

#### Batching and concurrent requests

Before rudof validates a shapemap with ShEx against an endpoint, it fetches the arcs that the shapes of its nodes need. Each SPARQL query (`VALUES ?s { ... }`) asks about up to `max_nodes_per_query` nodes (default 20). rudof keeps up to `max_concurrent_requests` of these queries (default 1) running at the same time. For example, a shapemap of 100 nodes takes 5 requests instead of 100.

The validation still fetches one at a time the nodes that it reaches only through shape references. Each request also waits for the minimum request interval. Concurrent requests help only when the interval is shorter than the response time of the endpoint. For a public endpoint with 1100 ms, `max_concurrent_requests` changes nothing.

`max_nodes_per_query = 1` turns off batching. Some endpoints cut results at a maximum number of rows without a warning. For this reason, rudof does not use the result of a batch that has 1000 rows or more. It fetches the nodes of that batch one at a time. With the `dereference` strategy, each node is one request, but `max_concurrent_requests` lets several requests run at the same time.

These options override the configuration for one run:

- The CLI options `--max-concurrent-requests N` and `--max-nodes-per-query N`.
- The `max_concurrent_requests` and `max_nodes_per_query` arguments of `read_data` in Python.
- The `maxConcurrentRequests` and `maxNodesPerQuery` options of `useEndpoint` in WebAssembly.

### `[rdf.visualization]`

Controls the appearance of `--result-format svg`/`png`/`plantuml` graph output.

| Key | Type | Default | Description |
|---|---|---|---|
| `uri_style` | [node style](#node-style-fields) | blue outline, white fill, rounded | Style for IRI nodes. |
| `bnode_style` | [node style](#node-style-fields) | blue outline, gray fill, rounded | Style for blank nodes. |
| `literal_style` | [node style](#node-style-fields) | black outline, cyan fill, square | Style for literal nodes. |
| `short_literals` | boolean | `true` | Draws numbers and booleans as Turtle writes them, for example `1984` instead of `"1984"^^xsd:integer`. See [Short literals](#short-literals). |
| `predicate_nodes` | `"none"` \| `"all"` \| `"described"` | `"none"` | The predicates that are nodes of the graph. See [Predicate nodes](#predicate-nodes). |
| `reifier_style` | [node style](#node-style-fields) | black outline, dark blue fill, square | Style of the reifiers that `attach_reifiers` draws. |
| `asserted_style` | [node style](#node-style-fields) | black outline, white fill, square | Style for asserted triple nodes. |
| `non_asserted_style` | [node style](#node-style-fields) | blue dashed outline, white fill, square | Style for non-asserted (quoted) triple nodes. |
| `subject_arrow_style` | [arrow style](#arrow-style-fields) | blue, dashed | Style for subject-role arrows. |
| `predicate_arrow_style` | [arrow style](#arrow-style-fields) | red, dashed | Style for predicate-role arrows. |
| `object_arrow_style` | [arrow style](#arrow-style-fields) | green, dashed | Style for object-role arrows. |
| `subject_label` | string | `"subject"` | Label used for a triple term's subject role. |
| `predicate_label` | string | `"predicate"` | Label used for a triple term's predicate role. |
| `object_label` | string | `"object"` | Label used for a triple term's object role. |
| `reifies_label` | string | `"reifies"` | Label used for the reification relationship. |
| `subject_text` | string | `"subj"` | Short text on the subject arrow. |
| `predicate_text` | string | `"pred"` | Short text on the predicate arrow. |
| `object_text` | string | `"obj"` | Short text on the object arrow. |
| `unasserted_triple_shape` | `"cloud"` \| `"rectangle"` | `"cloud"` | Shape of the node of a non-asserted triple term that is not embedded. |
| `asserted_triple_shape` | `"cloud"` \| `"rectangle"` | `"rectangle"` | Shape of the node of an asserted triple term that is not embedded. |
| `embed_triple_terms` | boolean | `true` | Draws each triple term as one box that contains its subject, an arrow with its predicate, and its object. See [Embedded triple terms](#embedded-triple-terms). |
| `merge_reifiers` | boolean | `false` | Draws a reifier as the box or node of the triple term that it reifies. See [Merged reifiers](#merged-reifiers). |
| `attach_reifiers` | boolean | `true`, or `false` if `merge_reifiers = true` | Draws a reifier on the border of the box of the triple term that it reifies. It needs `embed_triple_terms = true`. See [Attached reifiers](#attached-reifiers). |
| `reifier_shape` | `"hexagon"` \| `"rectangle"` \| `"rounded_rectangle"` \| `"ellipse"` \| `"barrel"` | `"hexagon"` | Shape of the reifiers that `attach_reifiers` draws. PlantUML always draws a square. |
| `asserted_triple_term_style` | [node style](#node-style-fields) | blue outline, light blue fill, rounded | Style of the box of an embedded asserted triple term. |
| `non_asserted_triple_term_style` | [node style](#node-style-fields) | gray dashed outline, light gray fill, rounded | Style of the box of an embedded non-asserted triple term. |
| `asserted_triple_term_outline` | `"rectangle"` \| `"cloud"` | `"rectangle"` | Outline of the box of an embedded asserted triple term. |
| `non_asserted_triple_term_outline` | `"rectangle"` \| `"cloud"` | `"rectangle"` | Outline of the box of an embedded non-asserted triple term. |
| `named_graph_style` | [node style](#node-style-fields) | green outline, light green fill, rounded | Style of the figure around the triples of a named graph. See [Named graphs](#named-graphs). |
| `named_graph_outline` | `"rectangle"` \| `"cloud"` | `"rectangle"` | Outline of the figure around the triples of a named graph. |
| `graph_name_style` | [node style](#node-style-fields) | black outline, dark green fill, rounded | Style of the name of a named graph, on the border of its figure. |
| `graph_name_shape` | `"rounded_rectangle"` \| `"rectangle"` \| `"hexagon"` \| `"ellipse"` \| `"barrel"` | `"rounded_rectangle"` | Shape of the name of a named graph. PlantUML always draws a square. |

#### Short literals

By default, rudof draws the short form of Turtle for a number or a boolean, for example `1984`. If you set `short_literals = false`, rudof draws the datatype, `"1984"^^xsd:integer`. The style of the literals does not change.

Turtle has a short form for some values of `xsd:integer`, `xsd:decimal`, `xsd:double` and `xsd:boolean`. If the short form is a different literal, rudof draws the datatype. For example, `"1984"^^xsd:decimal` keeps its datatype, because `1984` is an integer. Strings always have quotes, so `"1984"` and `1984` are different nodes.

```toml
[rdf.visualization]
short_literals = false
```

#### Predicate nodes

`predicate_nodes` selects how rudof draws the predicates:

- `"none"`: each predicate is the label of an arrow.
- `"all"`: each predicate is a node.
- `"described"`: a predicate is a node only if it is also the subject or the object of a triple. The other predicates are labels.

A predicate node has no border. All the triples with the same predicate share its node. rudof draws a line from each subject to the predicate, and an arrow from the predicate to each object.

If several triples share a predicate node, the diagram does not show which subject goes with which object. For example, `:a :p :b` and `:c :p :d` give the same diagram as `:a :p :d` and `:c :p :b`. Use `"none"` if you need to see each triple.

The box of an embedded triple term keeps its predicate inside. If you use `"all"` or `"described"` and that predicate is also a subject or an object, rudof does not embed the triple term. It draws three arrows to the subject, the predicate node and the object.

```toml
[rdf.visualization]
predicate_nodes = "described"
```

The option `--predicate-nodes` of [`rudof data`](../cli_usage/data.md#predicates-as-nodes) goes before this key.

#### Embedded triple terms

By default, rudof draws each triple term as one box. The box contains the subject, an arrow with the predicate, and the object. Nested triple terms are nested boxes. If you set `embed_triple_terms = false`, rudof draws a triple term as a small node with three arrows to its subject, predicate and object.

The subject and the object in the box are the same nodes as in the rest of the graph. Other arrows can start or end at them. If the triple term is also asserted, the arrow in the box is the asserted triple, and rudof does not draw it twice.

rudof draws every node once. A node can be the subject or the object of several triple terms. The `d3`, `cytoscape` and `jointjs` engines then draw boxes that overlap at that node. If you drag a box, its subject and object move with it. If you drag a node, every box around it follows.

The `plantuml` and `graphviz` engines cannot draw boxes that overlap. The first box gets the shared node. rudof puts asserted triple terms first. Each other triple term is a small box with its predicate. A dashed line joins it to its subject, and a dashed arrow joins it to its object.

The style of the box tells asserted triple terms from non-asserted ones. By default, an asserted triple term has a solid blue outline, and a non-asserted one has a dashed gray outline. The `*_triple_term_style` and `*_triple_term_outline` keys change this. A `"cloud"` outline needs the `plantuml` engine. The other engines draw a box with rounded corners instead.

If the predicate of a triple term is the subject of other triples, the predicate needs its own node. rudof then draws that triple term with the three arrows.

```toml
[rdf.visualization]
non_asserted_triple_term_outline = "cloud"

[rdf.visualization.non_asserted_triple_term_style]
line_color = "blue"
line_thickness = 2
background_color = "white"
round_corner = 0
line_style = "dotted"
```

#### Merged reifiers

A reifier is a node with an `rdf:reifies` arrow to a triple term. The annotation syntax `{| ... |}` creates one. By default, rudof draws the reifier on the border of the triple term. See [Attached reifiers](#attached-reifiers).

If you set `merge_reifiers = true`, rudof draws the reifier as the triple term. The arrows that start or end at the reifier start or end at the triple term instead. rudof does not draw the reifier node or its `rdf:reifies` arrow. This works with and without `embed_triple_terms`.

rudof merges a reifier only if all these conditions are true:

- The reifier reifies one triple term only.
- The triple term has no other reifier.
- The reifier is the subject or the object of other triples.
- The reifier is not inside a triple term.

Otherwise, rudof draws the reifier as its own node. In this way, a triple term never stands for two reifiers, and no triple is lost.

```toml
[rdf.visualization]
merge_reifiers = true
```

#### Attached reifiers

By default, rudof draws each reifier as a small hexagon on the border of its triple term. The arrows that start or end at the reifier start or end at the hexagon. rudof does not draw the `rdf:reifies` arrow, because the place of the hexagon shows it. A triple term can have several reifiers, and each one has its own hexagon.

A hexagon without a text is a blank node. If the reifier has an IRI, the hexagon has its name.

rudof attaches a reifier only if all these conditions are true:

- The reifier reifies one triple term only.
- rudof draws that triple term as one box. See [Embedded triple terms](#embedded-triple-terms).
- The reifier is not inside a triple term.

Otherwise, rudof draws the reifier as its own node, with an `rdf:reifies` arrow to the triple term. To draw all the reifiers in this way, set `attach_reifiers = false`.

If you set `merge_reifiers = true`, the default of `attach_reifiers` is `false`. If you set both keys to `true`, rudof attaches the reifiers that it can attach. It merges the others if the conditions of [Merged reifiers](#merged-reifiers) are true.

The engines have some differences:

- `plantuml` draws a square, because its ports have no other shape. It writes the name of the reifier next to the square.
- `graphviz` draws the shape inside the box, next to the border.
- `d3`, `cytoscape` and `jointjs` draw the shape on the border, near the nodes that its arrows join. If you drag a box, its reifiers follow it.

`reifier_shape` and `reifier_style` change the shape and the colors:

```toml
[rdf.visualization]
reifier_shape = "ellipse"

[rdf.visualization.reifier_style]
background_color = "#E97132"
line_color = "black"
line_thickness = 1
```

#### Named graphs

rudof draws each named graph as a figure around its triples, with its name on the border. See [Draw a dataset](../guides/named-graphs.md#draw-a-dataset).

The engines have some differences:

- `plantuml` draws a square on the border, and writes the name of the graph next to it.
- `graphviz` draws the name inside the figure, next to the border.
- `d3`, `cytoscape` and `jointjs` draw the name on the top or the bottom border, near the nodes that its arrows join.

A `"cloud"` outline needs the `plantuml` engine. The other engines draw a figure with rounded corners instead.

```toml
[rdf.visualization]
named_graph_outline = "cloud"
graph_name_shape = "hexagon"

[rdf.visualization.named_graph_style]
line_color = "blue"
background_color = "white"
```

#### Node-style fields

Each `*_style` above (except the arrow ones) is a table with these keys:

| Key | Type | Description |
|---|---|---|
| `line_color` | color name | Outline color. |
| `line_thickness` | integer | Outline thickness. If the table does not have this key, the thickness is `10`. |
| `background_color` | color name | Fill color. |
| `round_corner` | integer | Corner radius (`0` = square corners). |
| `line_style` | `"normal"` \| `"bold"` \| `"dashed"` \| `"dotted"` | Outline style. The default is `"normal"`. |

Valid color names (snake_case): `white`, `black`, `cyan`, `gray`, `red`, `green`, `blue`,
`yellow`, `light_blue`, `light_green`, `light_coral`, `light_gray`.
A color can also be a number, such as `#E97132`: two hexadecimal digits for each of red, green and blue.

#### Arrow-style fields

| Key | Type | Description |
|---|---|---|
| `line_color` | color name | Arrow line color (see the color list above). |
| `line_thickness` | `"bold"` \| `"normal"` \| `"dashed"` \| `"dotted"` | Arrow line style. |
| `text_color` | color name | Color of the arrow's label text. |

```toml
[rdf.visualization.uri_style]
line_color = "blue"
line_thickness = 1
background_color = "white"
round_corner = 25
```

### `[rdf.qlever]`

This section applies only to RDF data in a [QLever](https://github.com/ad-freiburg/qlever) Docker container (`--backend qlever`). Every key is optional. rudof sets an option of the QLever process only for the keys that you set.

| Key | Type | Default | Description |
|---|---|---|---|
| `image_name` | string | `"adfreiburg/qlever"` | Docker image to run. |
| `image_tag` | string | `"0.7.0"` | Docker image tag. |
| `index_dir` | path, optional | `<cache dir>/rudof/qlever/<hash>` | The host folder for the QLever index. The `--qlever-index-dir <DIR>` option sets it for one run and has priority over this key. If unset, rudof logs the folder at startup, so that you can reuse it later or copy it to another machine. If the folder already has a complete index, rudof does not build it again. |
| `index_name` | string | `"default"` | Index base name (QLever's `-i`). |
| `auto_delete_if_created` | boolean | `false` | Delete the index directory when the container is dropped, if this run created it. |
| `stxxl_memory` | string, optional | unset | STXXL memory for index building. |
| `parser_buffer_size` | string, optional | unset | `--parser-buffer-size`. |
| `parser_parallel` | boolean, optional | unset (QLever default: on) | `--parse-parallel`. |
| `container_memory` | string, optional | unset | Docker container `--memory` cap. |
| `container_memory_swap` | string, optional | unset | Docker container `--memory-swap` cap. |
| `host_port` | integer, optional | unset (ephemeral port) | Pin the host-side port instead of picking one automatically. |
| `container_port` | integer | `7001` | Container-side port. |
| `access_token` | string, optional | unset | QLever `-a` admin access token. Never written back out by `rudof config` when unset. |
| `num_simultaneous_queries` | integer, optional | unset | QLever `-j`. |
| `memory_max_size` | string, optional | `"5G"` | Server memory limit (QLever `-m`). |
| `cache_max_size` | string, optional | `"2G"` | Cache size (QLever `-c`). |
| `cache_max_size_single_entry` | string, optional | `"1G"` | Max cacheable single-entry size (QLever `-e`). |
| `lazy_result_max_cache_size` | string, optional | unset | QLever `-E`. |
| `cache_max_num_entries` | integer, optional | unset | QLever `-k`. |
| `no_patterns` | boolean | `false` | QLever `-P`. |
| `no_pattern_trick` | boolean | `false` | QLever `-T`. |
| `text` | boolean | `false` | QLever `-t`. |
| `only_pso_and_pos_permutations` | boolean | `false` | QLever `-o`. |
| `default_query_timeout` | string, optional | unset | QLever `-s`. |
| `service_max_value_rows` | integer, optional | unset | QLever `-S`. |
| `throw_on_unbound_variables` | boolean | `false` | QLever `--throw-on-unbound-variables`. |
| `run_as_host_user` | boolean | `true` | Run the container as the host UID/GID instead of root. |
| `container_label` | string, optional | unset | Extra Docker label on the spawned container. |
| `server_readiness_timeout_secs` | integer | `60` | How long to wait for the QLever server to become ready. |

## `[shex]` — ShEx schema handling

Source: [`shex_validation/src/shex_config.rs`](https://github.com/rudof-project/rudof/blob/master/shex_validation/src/shex_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `base_iri` | IRI string | unset | The default base IRI to resolve relative IRIs in a ShEx schema. If unset, rudof uses the top-level `base_iri`. |
| `shex_format` | `"shexc"` \| `"shexj"` \| an RDF format name | `"shexc"` | The format of ShEx schemas read from files: `shexc` or `shex` for ShExC, `shexj` or `json` for ShExJ, or an RDF format name (for example `turtle`) for a schema in RDF. |
| `check_well_formed` | boolean | `true` | Check that the schema is well-formed after parsing. |
| `show_extends` | boolean | `true` | Include EXTENDS relationships when showing a schema (`shex` command). |
| `show_imports` | boolean | `true` | Include import information when showing a schema. |
| `show_shapes` | boolean | `true` | Include the shape list when showing a schema. |
| `show_dependencies` | boolean | `false` | Include shape dependency information when showing a schema. |
| `show_ir` | boolean | `false` | Show the compiled Schema Internal Representation instead of the source syntax. |

## `[shex_validator]` — ShEx validation

Source: [`shex_validation/src/validator_config.rs`](https://github.com/rudof-project/rudof/blob/master/shex_validation/src/validator_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `max_steps` | integer, optional | unset (unbounded) | Maximum number of validation steps before giving up. |
| `check_negation` | boolean | `true` | Check the ShEx negation requirement during validation. |
| `width` | integer | `80` | Line width used when pretty-printing validation output. |
| `show_intermediate_results` | boolean | `false` | Print the result of each node and shape as soon as the validator knows it. |
| `conformant_color` | color name | `"green"` | Color of the word `conformant` in the intermediate results. |
| `non_conformant_color` | color name | `"red"` | Color of the word `non-conformant` in the intermediate results. |
| `shapemap` | table | see below | ShapeMap display settings. |

External-shape resolvers (used to resolve `EXTERNAL` shape declarations) are configured
programmatically (`add_external_resolver`) or via CLI flags, not through `rudof.toml`.

### `[shex_validator.shapemap]`

| Key | Type | Default | Description |
|---|---|---|---|
| `nodes_pm` | table (`alias = "iri"`) | empty | Prefix map used to abbreviate node IRIs in ShapeMap output. |
| `shapes_pm` | table (`alias = "iri"`) | empty | Prefix map used to abbreviate shape-label IRIs in ShapeMap output. |
| `ok_text` | string | `"OK"` | Text shown for a passing result. |
| `fail_text` | string | `"FAIL"` | Text shown for a failing result. |

## `[shacl]` — SHACL validation

Source: [`shacl/src/validator/config.rs`](https://github.com/rudof-project/rudof/blob/master/shacl/src/validator/config.rs)

Not available on WebAssembly. This section also contains a copy of `[rdf]`, which rudof always replaces with the top-level `[rdf]` (see [Base IRI propagation](#base-iri-propagation)). You cannot set that copy.

| Key | Type | Default | Description |
|---|---|---|---|
| `store_errors` | boolean | `true` | Keep the violations in the `ValidationReport`. If `false`, `conforms` is still correct, but the report has no detail for each violation. This uses less memory when you need only the result. |
| `store_evidences` | boolean | `false` | Also keep evidence for *why* each `(node, shape)` pair conforms, not just why it fails. Off by default since most validation runs only care about violations. |
| `evidence_shapes_only` | boolean | `false` | If `store_evidences` is on, keep only the summary evidence of each shape (one for each conforming `(node, shape)` pair with its own targets, for example "conforms to `:PersonShape`"). The evidence for each constraint component (`sh:datatype`, `sh:minCount` and others) is dropped. No effect if `store_evidences` is off. |
| `recursion_semantics` | `"none"` \| `"lfp"` \| `"gfp"` | `"lfp"` | Whether rudof accepts a shape that references itself, and how it resolves a cycle in the data. `none` rejects such a shapes graph when it loads. `lfp` (least fixed point, the default) accepts it: a node in a cycle does not conform, unless rudof can show conformance without the cycle. `gfp` (greatest fixed point) accepts it: a node in a cycle conforms, if that assumption is consistent. See the notes below the table. The old names `"cautious"` and `"brave"` (up to 0.3.26) are still aliases of `"lfp"` and `"gfp"`. |
| `allow_service` | boolean | `true` | Whether the SPARQL queries of a shapes graph can use `SERVICE`, which sends requests to other endpoints. If `false`, a shapes graph with `SERVICE` is an error, and rudof does not run its queries. It applies to validation and to the inference rules of SHACL. See [Queries to other endpoints](../cli_usage/shacl_validate.md#queries-to-other-endpoints). |
| `fetch_strategy` | `"on-demand"` \| `"by-shape"` | `"on-demand"` | How rudof fetches the data of a SPARQL endpoint. `on-demand` fetches the data of each focus node when the validation needs it. `by-shape` fetches the data shape by shape before the validation, with many nodes in each query. No effect on data in memory. See [Validating against a SPARQL endpoint](../cli_usage/shacl_validate.md#validating-against-a-sparql-endpoint). |
| `prefetch_batch_size` | integer | `50` | With `by-shape`, the number of nodes one query fetches the data of. |
| `prefetch_max_rounds` | integer | `16` | With `by-shape`, how many shape references deep the data is fetched in advance, from the shapes with targets. Deeper data is fetched on demand. |
| `max_results` | integer, optional | unset (unbounded) | The maximum number of results and evidences for the validation of one shape. The count includes the nested shapes and the `sh:detail` results of each. If the validation reaches the maximum, it stops with an error. Evidences count only if `store_evidences` is on. A nested `sh:property` shape reports a result for each path that reaches its node. Data where many paths meet, such as a chain of diamonds, can use memory that grows exponentially with the depth of the shapes. This limit prevents that. Like any error, it ends the validation, also inside `sh:not`, `sh:and`, `sh:xone` and `sh:qualifiedValueShape`. |

`store_errors`, `store_evidences` and `evidence_shapes_only` change only the content of the report, never the conformance result. `recursion_semantics` is different. With `none`, a schema with a cyclic shape reference is an error. For a shapes graph with no cycles, this key has no effect.

Notes on `recursion_semantics`:

- A cycle of monotonic constructs only (`sh:and`, `sh:or`, `sh:node`, `sh:property`, `sh:minCount`, `sh:closed` and others) is always sound with `lfp` and `gfp`.
- A cycle with a negating constraint (`sh:not`, `sh:xone` and others) is also sound if it is stratified. Stratified means that each such constraint points to a shape that does not depend on recursion.
- If negation points back into a recursive shape, there is no safe order to resolve it. rudof always rejects it, with any value of this key. See [Recursion and negation](../cli_usage/shacl_validate.md#recursion-and-negation).

```toml
[shacl]
store_errors = true
store_evidences = false
evidence_shapes_only = false
recursion_semantics = "lfp"
allow_service = true
fetch_strategy = "on-demand"
prefetch_batch_size = 50
prefetch_max_rounds = 16
```

### `[shacl.visualization]`

Source: [`shacl/src/visualizer/shacl_visualization_config.rs`](https://github.com/rudof-project/rudof/blob/master/shacl/src/visualizer/shacl_visualization_config.rs)

These keys control how `rudof shacl` draws a shapes graph with the `plantuml`, `svg`, `png` and `html` result formats. See [Shapes visualization](../cli_usage/shacl.md#shapes-visualization).

| Key | Type | Default | Description |
|---|---|---|---|
| `shape_style` | [node style](#node-style-fields) | green outline, light green fill, square | Style of the boxes of shapes. |
| `logical_style` | [node style](#node-style-fields) | black outline, white fill, square | Style of the boxes of `sh:or`, `sh:and`, `sh:xone` and `sh:not`. |

```toml
[shacl.visualization.shape_style]
line_color = "black"
line_thickness = 1
background_color = "yellow"
round_corner = 10
```

## `[shex2uml]` — ShEx → UML/PlantUML conversion

Source: [`shapes_converter/src/shex_to_uml/shex2uml_config.rs`](https://github.com/rudof-project/rudof/blob/master/shapes_converter/src/shex_to_uml/shex2uml_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `plantuml_path` | path | `$PLANTUML` env var, else `"plantuml.jar"` | Path to the PlantUML jar used to render diagrams. |
| `annotation_label` | list of IRIs | `[rdfs:label]` | IRIs used as annotation labels in the diagram. |
| `replace_iri` | boolean | `false` | Replace IRIs with their labels (from `annotation_label`) in the diagram. |
| `shadowing` | boolean | `true` | Use shadows for the shapes in the diagram. Only the PlantUML engine uses it. Graphviz ignores it. |
| `line_type` | `"orthogonal"` \| `"polyline"` \| `"default"` | `"default"` | Connector line style. |
| `direction` | `"left_to_right"` \| `"top_to_bottom"` | `"top_to_bottom"` | Diagram layout direction. |
| `collapse_expressions` | boolean | `true` | Write a small expression without shapes, such as `xsd:string OR xsd:integer`, as text in the box. With `false`, every operator is a node. |
| `max_collapsed_operands` | integer | `4` | The maximum number of operands in an expression that is text. |
| `keyword_color` | color name | `#1F5F9F` | The color of `start` and of the keywords in the boxes, such as `CLOSED`, `EXTRA` and `OR`. |
| `and`, `or`, `not`, `group`, `reifiers` | tables | see [the nodes of the operators](#shex2umland-shex2umlor-shex2umlnot-shex2umlgroup-and-shex2umlreifiers) | The shapes and the colors of the operators. |
| `class_skin` | table | see [`[shex2uml.class_skin]`](#shex2umlclass_skin) | Border/background/arrow colors for class boxes. Read by both visualization engines (see `--viz-engine` in [convert](../cli_usage/convert.md#choosing-a-visualization-engine)), so `svg`/`png` output looks the same regardless of which one generated it. |

### `[shex2uml.and]`, `[shex2uml.or]`, `[shex2uml.not]`, `[shex2uml.group]` and `[shex2uml.reifiers]`

These tables have the look of the nodes `AND`, `OR` and `NOT`. The table `group` is for the groups of properties, `EACH OF` and `ONE OF`. The table `reifiers` is for the node `{| |}` of a triple that has reifiers. All the keys are optional.

| Key | Type | Description |
|---|---|---|
| `shape` | `"hexagon"` \| `"barrel"` \| `"ellipse"` \| `"rounded_rectangle"` \| `"rectangle"` | The shape of the node. Graphviz has no barrel, and draws a high box with round corners. |
| `background_color` | color name | Fill color. |
| `line_color` | color name | Outline color. |
| `text_color` | color name | Color of the text. |

The defaults are:

```toml
[shex2uml.and]
shape = "hexagon"
background_color = "#156082"
line_color = "#042433"
text_color = "white"

[shex2uml.or]
shape = "barrel"
background_color = "#E97132"
line_color = "#7F350F"
text_color = "white"

[shex2uml.not]
shape = "rounded_rectangle"
background_color = "#C00000"
line_color = "#600000"
text_color = "white"

[shex2uml.group]
shape = "ellipse"
background_color = "#595959"
line_color = "black"
text_color = "white"

[shex2uml.reifiers]
shape = "ellipse"
background_color = "#6A3D9A"
line_color = "#351E4D"
text_color = "white"
```

### `[shex2uml.class_skin]`

| Key | Type | Default | Description |
|---|---|---|---|
| `border_color` | color name | `black` | Class box outline color. |
| `background_color` | color name | `light_blue` | Class box fill color. |
| `arrow_color` | color name | `black` | Default color for association/generalization arrows. |

Same color names as [`[rdf.visualization]`](#rdfvisualization) above.

```toml
[shex2uml.class_skin]
border_color = "black"
background_color = "light_blue"
arrow_color = "black"
```

## `[shex2html]` — ShEx → HTML conversion

Source: [`shapes_converter/src/shex_to_html/shex2html_config.rs`](https://github.com/rudof-project/rudof/blob/master/shapes_converter/src/shex_to_html/shex2html_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `title` | string | `"ShEx schema"` | Title used in the generated HTML pages. |
| `landing_page` | string | `"index.html"` | Filename of the generated landing page. |
| `shape_template` | string | `"shape.html"` | Filename of the per-shape page template. |
| `template_folder` | string, optional | unset | The folder with the [templates](../cli_usage/convert.md#from-shex-to-html) of the pages. The conversion needs this key or the `--templates-folder` option. |
| `css_file` | string | `"shex2html.css"` | Generated stylesheet filename. |
| `target_folder` | path | `"."` | Output directory for the generated site. |
| `property_color` | string | `"blue"` | Color used for property names in the generated pages. |
| `annotation_label` | list of IRIs | `[rdfs:label]` | Same as `[shex2uml].annotation_label`, used for the embedded diagrams. |
| `replace_iri_by_label` | boolean | `true` | Replace IRIs with their labels in the generated pages. |
| `embed_svg_schema` | boolean | `true` | Embed an SVG diagram of the whole schema on the landing page. |
| `embed_svg_shape` | boolean | `true` | Embed an SVG diagram on each shape's own page. |

## `[shacl2shex]` — SHACL → ShEx conversion

Source: [`shapes_converter/src/shacl_to_shex/shacl2shex_config.rs`](https://github.com/rudof-project/rudof/blob/master/shapes_converter/src/shacl_to_shex/shacl2shex_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `starting_shapes_mode` | `"non-bnodes"` | `"non-bnodes"` | How rudof selects the starting shapes of the ShEx schema. The only mode is "shapes that are not blank nodes". |
| `embed_bnodes` | boolean | `false` | Embed blank-node shapes inline instead of giving them their own top-level shape. |
| `add_target_class` | boolean | `false` | Add an `rdf:type` triple constraint to each shape with target classes, for example `EXTRA a { a [ ex:Person ] }` for `sh:targetClass ex:Person`. |

> [!NOTE]
> `[shacl2shex].shacl` is a copy of `[shacl]`, but `resolve()` does not replace it, unlike the copies in [Base IRI propagation](#base-iri-propagation). To give `shacl2shex` SHACL settings that differ from the top-level `[shacl]`, set `[shacl2shex.shacl]`.

## `[tap]` — DCTAP (CSV) handling

Source: [`dctap/src/tap_config.rs`](https://github.com/rudof-project/rudof/blob/master/dctap/src/tap_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `delimiter` | single character | `,` | Column delimiter in the DCTAP CSV. |
| `quote` | single character | `"` | Quote character for CSV fields. |
| `flexible` | boolean | `true` | Allow rows to have a varying number of fields instead of erroring on mismatch. |
| `picklist_delimiter` | single character | `\|` | Delimiter between values inside a picklist cell. |
| `value_shape_delimiter` | single character | `' '` (space) | Delimiter between values inside a value-shape cell. |
| `property_placeholders` | table, optional | empty | Experimental. Value generators for each property ID. See below. |
| `empty_property_placeholder` | table, optional | unset | *Experimental.* Value generator used for rows with an empty property ID. |

A placeholder is a table with a `stem`. If a `propertyId` cell is exactly `x`, this example replaces it with `pending0`, `pending1` and so on. See [`rudof dctap`](../cli_usage/dctap.md#configuration-file).

```toml
[tap.property_placeholders.x]
stem = "pending"
```

## `[tap2shex]` — DCTAP → ShEx conversion

Source: [`shapes_converter/src/tap_to_shex/tap2shex_config.rs`](https://github.com/rudof-project/rudof/blob/master/shapes_converter/src/tap_to_shex/tap2shex_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `base_iri` | IRI string | `"http://default/"` | Base IRI for the names of the profile without a prefix, such as `Person`. |
| `datatype_base_iri` | IRI string, optional | unset | Base IRI used to resolve bare datatype names from the DCTAP `valueDatatype` column. |
| `prefixmap` | table (`alias = "iri"`) | `dc`, `rdf`, `rdfs`, `sh`, `xsd`, and an empty-alias prefix for `http://example.org/` | Prefixes used in the generated ShEx schema. |

## `[shex2sparql]` — ShEx → SPARQL conversion

Source: [`shapes_converter/src/shex_to_sparql/shex2sparql_config.rs`](https://github.com/rudof-project/rudof/blob/master/shapes_converter/src/shex_to_sparql/shex2sparql_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `this_variable_name` | string | `"this"` | SPARQL variable name used for "the focus node" in generated queries. |

## `[service]` — SPARQL service description

Source: [`sparql_service/src/service_config.rs`](https://github.com/rudof-project/rudof/blob/master/sparql_service/src/service_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `base_iri` | IRI string | unset (inherits the top-level `base_iri`) | Base IRI used when resolving relative IRIs in a SPARQL service description. |

## `[comparator]` — shape comparison

Source: [`shapes_comparator/src/comparator_config.rs`](https://github.com/rudof-project/rudof/blob/master/shapes_comparator/src/comparator_config.rs)

| Key | Type | Default | Description |
|---|---|---|---|
| `ignore_value_constraints` | boolean | `false` | Ignore the value constraints of the properties when rudof compares two shapes. |
| `prefixes_equivalences` | list of `[iri, iri]` pairs | empty | Pairs of IRIs that rudof treats as equivalent prefixes when it compares shapes, for example `[["http://a/", "http://b/"]]`. |

## `[pg]` — property graphs

### `[pg.visualization]`

Source: [`pgschema/src/visualizer/pg_visualizer_config.rs`](https://github.com/rudof-project/rudof/blob/master/pgschema/src/visualizer/pg_visualizer_config.rs)

These keys control how `rudof data --data-format pg` draws a property graph, and how `rudof pgschema` draws a PG-Schema, with the `plantuml`, `svg`, `png` and `html` result formats. See [Property graph visualization](../cli_usage/data.md#property-graph-visualization) and [Schema visualization](../cli_usage/pgschema.md#schema-visualization).

| Key | Type | Default | Description |
|---|---|---|---|
| `node_style` | [node style](#node-style-fields) | blue outline, light blue fill, square | Style of the boxes of nodes and node types. |
| `edge_style` | [node style](#node-style-fields) | red outline, light coral fill, square | Style of the boxes of edges and edge types. |
| `show_ids` | boolean | `true` | Shows the identifier or the type name before the labels, as in `n1 : Person` or `PersonType : Person`. If it is `false`, the box shows the labels only. |

```toml
[pg.visualization]
show_ids = false

[pg.visualization.edge_style]
line_color = "black"
line_thickness = 1
background_color = "yellow"
round_corner = 10
```

## `[viz]` — diagram appearance

Source: [`rudof_viz/src/config.rs`](https://github.com/rudof-project/rudof/blob/master/rudof_viz/src/config.rs)

These keys control how diagrams look, for every visualization engine. Each engine uses the keys that it can show. See [Diagram layouts](../cli_usage/convert.md#diagram-layouts) for examples.

| Key | Type | Default | Description |
|---|---|---|---|
| `layout` | `"force"` \| `"layered"` \| `"circular"` \| `"radial"` | `"force"` | How the page places the boxes. `force` needs no extra library. The other layouts use Graphviz. |
| `edges` | `"straight"` \| `"curved"` \| `"spline"` \| `"polyline"` \| `"orthogonal"` | unset | The shape of the connectors. If unset, the interactive engines draw `straight` connectors with `force` and `spline` connectors with the Graphviz layouts. The `graphviz` and `plantuml` engines use the `line_type` of `[shex2uml]`, or their own default. |
| `direction` | `"top_to_bottom"` \| `"left_to_right"` | unset | The main direction of the connectors, for `force` and `layered`. If unset, rudof uses the `direction` of `[shex2uml]` for UML diagrams, and `top_to_bottom` for RDF data. |
| `spacing` | integer | unset | The space between the boxes, in pixels. The space between rows is 1.5 times larger. If unset, the interactive engines use 40, and the `graphviz` and `plantuml` engines use their own default. |

The layouts:

| `layout` | Result |
|---|---|
| `force` | Connected boxes attract each other. The other boxes push each other away. |
| `layered` | Boxes in rows that follow the connectors, with few crossings. It uses the Graphviz `dot` program. |
| `circular` | Boxes on circles. It uses the Graphviz `circo` program. |
| `radial` | Boxes on rings around a central box. It uses the Graphviz `twopi` program. |

The connector shapes:

| `edges` | Result |
|---|---|
| `straight` | Straight lines. Connectors between the same two boxes bend, so that they do not overlap. |
| `curved` | Every connector bends a little. |
| `spline` | Smooth curves that go around the boxes. The `force` layout draws `curved` connectors instead. |
| `polyline` | Straight segments that go around the boxes. The `force` layout draws `straight` connectors instead. |
| `orthogonal` | Horizontal and vertical segments only. |

Each engine uses these keys:

| Key | `d3` | `cytoscape` | `jointjs` | `graphviz` | `plantuml` |
|---|---|---|---|---|---|
| `layout` | All values | All values. `force` uses the `cose` layout of Cytoscape.js. | All values. JointJS has no force layout, so `force` places the boxes in rows. | All values. `force` gives the same result as `layered`. | Ignored. PlantUML always places the boxes in rows. |
| `edges` | All values | All values. Cytoscape.js draws `spline` and `curved` connectors through the bends of the Graphviz route, with round corners. | All values | All values | `orthogonal` and `polyline`. The other values give the PlantUML default. |
| `direction` | Yes | Yes | Yes | Yes | Yes |
| `spacing` | Yes | Yes | Yes | Yes | Yes |

With `orthogonal` connectors, the `graphviz` engine places the labels next to the connectors, because Graphviz cannot place them on the connectors.

With the `graphviz` engine, the `circular` and `radial` layouts need the `circo` and `twopi` layout plugins of Graphviz. Some Graphviz packages install only the `dot` plugin. Then rudof reports the error of Graphviz. To see the layouts that your Graphviz knows, run `dot -Kx`. Graphviz rejects the unknown layout `x` and lists the others.

The `d3`, `cytoscape` and `jointjs` pages do not need the `dot` command for the Graphviz layouts. The page loads Graphviz compiled to WebAssembly from the jsDelivr CDN. If the page cannot load it, the page uses the `force` layout and shows a note.

When you drag a box in a Graphviz layout, its connectors follow it. The other connectors keep the shape that Graphviz computed.

```toml
[viz]
layout = "layered"
edges = "orthogonal"
direction = "left_to_right"
```

### `[viz.d3]`

The keys that only the `d3` engine uses.

| Key | Type | Default | Description |
|---|---|---|---|
| `physics` | boolean | unset | If `true`, the other boxes move away when you drag a box. If unset, `true` with `force` and `false` with the Graphviz layouts. |

```toml
[viz.d3]
physics = true
```

## Full example

Combining several sections above into one file (based on
[`bindings/python/examples/example.toml`](https://github.com/rudof-project/rudof/blob/master/bindings/python/examples/example.toml)):

```toml
base_iri = "http://example.org/"
auto_base = false

[logging]
level = "info"

[rdf]
base_iri = "http://example.org/"

[rdf.endpoints.Wikidata]
name = "Wikidata"
query_url = "https://query.wikidata.org/sparql"

[rdf.endpoints.Wikidata.prefixmap]
wd = "http://www.wikidata.org/entity/"
wdt = "http://www.wikidata.org/prop/direct/"

[shex]
show_imports = true
show_dependencies = true

[shex_validator]
max_steps = 100
check_negation = true

[viz]
layout = "layered"

[tap]
delimiter = ","
flexible = true

[tap2shex]
base_iri = "http://example.org/"

[tap2shex.prefixmap]
dc = "http://purl.org/dc/terms/"
```

> [!TIP]
> To make a starting point for your own project, run `rudof config -o rudof.toml`. Then keep only the keys that you want to change.

# rudof node

`rudof node` shows the neighborhood of a node in an RDF graph: its predicates and its values.

For example, the file `simple.ttl` has this RDF graph:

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

You can download the file:

```sh
curl -o simple.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple.ttl
```

This command shows the node `:a`:

```sh
$ rudof node -n :a simple.ttl
Outgoing arcs
:a
├─── :birthdate ─► "1990-05-02"^^xsd:date
├─── :enrolledIn ─► :cs101
├─── :knows ─► :b
├─── :knows ─► :c
└─── :name ─► "Alice"
```

`-n` is the short form of `--node`. The value can be a prefixed name, such as `:a`, or a full IRI, such as `"<http://example.org/a>"`.

## Incoming arcs

By default, rudof shows the outgoing arcs: the triples that have the node as their subject. Use `-m incoming` to show the triples that have the node as their object. Use `-m both` to show the two:

```sh
$ rudof node -n :cs101 -m both simple.ttl
Outgoing arcs
:cs101
├─── :homePage ─► <http://cs.example.org>
└─── :name ─► "Computer Science"

Incoming arcs
:cs101
▲
└─── :enrolledIn ── :a
```

## Select predicates

Use `-p` to show only some predicates:

```sh
$ rudof node -n :a -p :name -p :knows simple.ttl
Outgoing arcs
:a
├─── :knows ─► :b
├─── :knows ─► :c
└─── :name ─► "Alice"
```

## Show more levels

Use `-d` to also show the nodes that the node points to. For example, `-d 2` shows two levels:

```sh
$ rudof node -n :a -p :enrolledIn -p :name -d 2 simple.ttl
Outgoing arcs
:a
├─── :enrolledIn ─► :cs101
│  └─── :name ─► "Computer Science"
└─── :name ─► "Alice"
```

## Data from a URL or from the standard input

The data can also be a URL that starts with `http://` or `https://`:

```sh
rudof node -n :a https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple.ttl
```

Use a hyphen (`-`) to read the data from the standard input:

```sh
$ cat simple.ttl | rudof node -n :b -
Outgoing arcs
:b
├─── :knows ─► :a
├─── :knows ─► :c
├─── :name ─► "Bob"
└─── :name ─► "Robert"
```

## IRI normalization modes
rudof reads the value of `--node` as a node selector of a ShapeMap. In a node selector, a full IRI needs angle brackets: `<http://example.org/a>`. rudof has two modes for IRIs without angle brackets.

### Lax mode (default)

In lax mode, rudof adds the angle brackets to a value that contains `://`. So these two commands are equivalent:

```sh
rudof node -n "http://example.org/a" simple.ttl
rudof node -n "<http://example.org/a>" simple.ttl
```

This rule is simple, and it has two limits:

- IRIs such as `urn:isbn:0451450523`, `mailto:` and `data:` IRIs do not contain `://`. They give an error. Write them in angle brackets.
- A prefixed name that contains `://` (for example `ex:path//resource`) is treated as a full IRI by mistake.

See [IRI normalization internals](../guides/iri-normalization.md) for details and planned improvements.

### Strict mode

Use `--strict-iris` to turn off normalization. Then angle brackets are always required, and a bare IRI gives a clear parse error. Use it in production pipelines, or if IRIs with schemes other than `http` appear.

```sh
rudof node -n "<http://example.org/a>" simple.ttl --strict-iris
```

## Options

```text
$ rudof node --help
Show information about a node in an RDF Graph

Usage: rudof node [OPTIONS] --node <Node> [DATA]...

Arguments:
  [DATA]...


Options:
  -n, --node <Node>
          Node to show information (can be a URI or prefixed name)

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

  -m, --show-node-mode <MODE>
          Mode used to show the node information

          [default: outgoing]
          [possible values: outgoing, incoming, both]

      --show-hyperlinks <SHOW_HYPERLINKS>
          Show hyperlinks in the output

          [possible values: true, false]

  -p, --predicates <PREDICATES>
          List of predicates to show (comma-separated, or repeat -p)

  -d, --depth <NUMBER>
          outgoing number of levels, default = 1

          [default: 1]

      --strict-iris
          Require <> brackets around IRIs (strict mode). By default bare http://… IRIs are accepted (lax mode).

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

- [`rudof data`](./data.md): show all the triples of a graph.
- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

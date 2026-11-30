# rudof data

The `data` command can be used to parse one or more RDF data files in different formats.

## Obtaining information about an RDF data file
Assuming the following content appears in a file called `simple.ttl`:

```turtle
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:a :name "Alice" ;
   :birthdate "1990-05-02"^^xsd:date ;
   :enrolledIn :cs101 .

:b :name "Bob", "Robert" .

:cs101 :name "Computer Science" .
```

The following command parses the file `simple.ttl` and shows its contents:

```sh
rudof data simple.ttl
```

## Converting between different RDF data syntaxes
It is possible to specify the output format to serialize the RDF data using the `-r` option. Possible values are: rdfxml, ntriples, trig, etc.:

```sh
rudof data -r rdfxml simple.ttl
```

The output would be something like:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<rdf:RDF xmlns="http://example.org/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:xsd="http://www.w3.org/2001/XMLSchema#" xmlns:its="http://www.w3.org/2005/11/its">
	<rdf:Description rdf:about="http://example.org/b">
		<name>Bob</name>
		<name>Robert</name>
	</rdf:Description>
	<rdf:Description rdf:about="http://example.org/cs101">
		<name>Computer Science</name>
	</rdf:Description>
	<rdf:Description rdf:about="http://example.org/a">
		<name>Alice</name>
		<birthdate rdf:datatype="http://www.w3.org/2001/XMLSchema#date">1990-05-02</birthdate>
		<enrolledIn rdf:resource="http://example.org/cs101"/>
	</rdf:Description>
</rdf:RDF>
```

It is possible to convert RDF data to a visual representation using the options `svg`, `png` or `plantuml` (see [RDF visualization](#rdf-visualization) section).

## Obtaining information about an RDF data located remotely
It is also possible to get RDF data from files which are remotely available through URIs like:

```sh
rudof data https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple.ttl
```

## Merging RDF data
The `data` command can also be used to parse more than one RDF data files, merge them and serialize them to any of the RDF formats supported.

We carse several files, merge and serialize them in any of the RDF supported formats.

```sh
rudof data user.ttl simple.ttl -r rdfxml -o output.rdf
```

> It is possible to serialize the files using a different format, like `ntriples`, `rdfxml`, etc.

This merges multiple files given to the *same* `data` call. Inside `rudof shell`, where separate `data` calls can chain across a session, a second `data FILE` instead *replaces* the currently loaded data by default — add `--merge` to merge instead. See [shell](./shell.md#loading-data-again-replace-or-merge).

## Reader mode
`--reader-mode` says how much the parser checks what it reads. It applies to every command that
reads RDF data, not just `data`.

In `strict` mode, the default, every term is validated. The first error stops
the whole document.

```sh
$ cat langstring.ttl
@prefix ex: <http://example.org/> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
ex:a ex:b "x"^^rdf:langString .

$ rudof data langstring.ttl
Error: ... Parser error at line 3 between columns 16 and 30: The datatype of a literal without a language tag must not be rdf:langString
```

In `lax` mode the document is assumed to be valid, which skips those checks and makes parsing
faster, and what cannot be read at all is skipped instead of stopping the document. It is best
effort.

```sh
rudof data --reader-mode lax langstring.ttl
```

## RDF visualization
It is possible to generate a visual representation of simple RDF graphs by using the `--result-format` option and selecting a visual format like `svg` or `png`.

By default this is rendered with PlantUML, so it is necessary to have the PlantUML binary downloaded and available through the `PLANTUML` variable — see [convert: Prerequisites](./convert.md#prerequisites) for how to set it up, and for the `--viz-engine graphviz` alternative (which needs Graphviz's `dot` on `PATH` instead, no environment variable required).

Another alternative is to use the `plantuml` result format to generate an intermediate file and pass that file to some PlantUML processor.

As an example, the following command generates a `plantuml` file:

```sh
rudof data examples/simple.ttl -r plantuml -o file.plantuml
```

If you have PlantUML available you can use directly:

```sh
rudof data examples/simple.ttl -r svg -o file.svg
```

To render with Graphviz instead, pass `--viz-engine graphviz`:

```sh
rudof data examples/simple.ttl -r svg --viz-engine graphviz -o file.svg
```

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
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg]

  -b, --base <IRI>
          Base IRI

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -r, --result-format <FORMAT>
          Output result format

          [default: turtle]
          [possible values: turtle, ntriples, jsonld, rdfxml, trig, n3, nquads, compact, json, plantuml, svg, png]

      --viz-engine <ENGINE>
          Visualization engine for image (SVG/PNG) result formats

          [default: plantuml]
          [possible values: plantuml, graphviz]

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

  -h, --help
          Print help (see a summary with '-h')
```

## See also

- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

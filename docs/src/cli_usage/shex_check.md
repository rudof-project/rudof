# rudof shex-check

`rudof shex-check` tells if a ShEx schema is well-formed. It reads the schema, compiles it and looks for negative cycles. It needs no RDF data and no ShapeMap.

A negative cycle is a shape that depends on its own negation. A validator cannot give a result for such a shape.

## Examples
### Check a well-formed schema

```sh
$ rudof shex-check -s examples/user.shex
Schema is valid: well-formed and contains no negative cycles.
```

### Check a schema with a negative cycle

```sh
$ rudof shex-check -s "PREFIX : <http://example.org/> :S { :p @:T } :T { :q NOT @:S }"
Schema contains negative cycles in its dependency graph:

Negative cycle #1:
  Shapes involved:
    - :S
    - :T

  Negative cycle path:
    :S <--[NOT]-- :T <-- :S
```

The shape `:S` needs a `:T`, and `:T` needs a node that is not an `:S`.

The exit code is `0` in both cases. Read the report to know the result. In [`rudof shell`](./shell.md), `shex-check` does not change the loaded schema.

## Options

```text
$ rudof shex-check --help
Check whether a ShEx schema is well-formed

Usage: rudof shex-check [OPTIONS] --schema <INPUT>

Options:
  -s, --schema <INPUT>      Schema, FILE, URI or - for stdin
  -f, --format <FORMAT>     Schema format (ShExC, ShExJ, Turtle, ...), default = ShExC [default: shexc] [possible values: internal, simple, shexc, shexj, json, jsonld, turtle, ntriples, rdfxml, trig, n3, nquads, plantuml, svg, png, html, binary]
  -b, --base <IRI>          Base IRI
  -c, --config-file <FILE>  Config file name
  -o, --output-file <FILE>  Output file name, default = terminal
      --force-overwrite     Force overwrite to output file if it already exists
  -h, --help                Print help
```

## See also

- [`rudof shex`](./shex.md): show and convert a ShEx schema.
- [`rudof shex-validate`](./shex_validate.md): validate RDF data with the schema.

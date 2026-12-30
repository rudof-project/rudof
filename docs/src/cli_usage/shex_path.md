# rudof shex-path

`rudof shex-path` selects parts of a ShEx schema with a [ShExPath](https://shexspec.github.io/spec/ShExPath). For example, `@:Person~:knows` selects the `:knows` triple constraint of the shape `:Person`.

The path uses the prefixes and the base of the schema. The result is a JSON array. Each selected element has two fields:

- `location`: where the element is in the ShExJ form of the schema, as a [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901).
- `value`: the element, as ShExJ.

See [ShExPath](../guides/shexpath.md) for the language.

## Examples
### Select a triple constraint

```sh
$ rudof shex-path -s "PREFIX : <http://example.org/> :Person { :name . ; :knows @:Person * }" \
    -p "@:Person~:knows"
[
  {
    "location": "/shapes/0/shapeExpr/expression/expressions/1",
    "value": {
      "max": -1,
      "min": 0,
      "predicate": "http://example.org/knows",
      "type": "TripleConstraint",
      "valueExpr": "http://example.org/Person"
    }
  }
]
```

### Select an atomic value

In ShExJ, a reference to a shape is the IRI of the shape:

```sh
$ rudof shex-path -s "PREFIX : <http://example.org/> :Person { :name . ; :knows @:Person * }" \
    -p "@:Person~:knows/valueExpr"
[
  {
    "location": "/shapes/0/shapeExpr/expression/expressions/1/valueExpr",
    "value": "http://example.org/Person"
  }
]
```

### A path that selects nothing

```sh
$ rudof shex-path -s "PREFIX : <http://example.org/> :Person { :name . }" -p "@:Nope"
[]
```

### A failed assertion

With `[assert ...]`, the path is an error if the condition is false. rudof writes the error to stderr, and the exit code is not zero:

```sh
$ rudof shex-path -s "PREFIX : <http://example.org/> :Person { :name . ; :knows @:Person * }" \
    -p "@:Person/expression/expressions/*[assert count() = 1]"
Error: ShEx error: Failed to evaluate the ShExPath '@:Person/expression/expressions/*[assert count() = 1]': ShExPath assertion failed on the item at "/shapes/0/shapeExpr/expression/expressions/0"
```

A path with a syntax error gives an error too.

## Options

```text
$ rudof shex-path --help
Select elements of a ShEx schema with a ShExPath

Usage: rudof shex-path [OPTIONS] --schema <INPUT> --path <SHEXPATH>

Options:
  -s, --schema <INPUT>      Schema, FILE, URI or - for stdin
  -f, --format <FORMAT>     Schema format (ShExC, ShExJ, Turtle, ...), default = ShExC [default: shexc] [possible values: internal, simple, shexc, shexj, json, jsonld, turtle, ntriples, rdfxml, trig, n3, nquads, plantuml, svg, png, html, binary]
  -b, --base <IRI>          Base IRI
  -p, --path <SHEXPATH>     ShExPath to evaluate, written with the prefixes and base of the schema
  -c, --config-file <FILE>  Config file name
  -o, --output-file <FILE>  Output file name, default = terminal
      --force-overwrite     Force overwrite to output file if it already exists
  -h, --help                Print help
```

## See also

- [ShExPath](../guides/shexpath.md): the language, and how to use it from Rust, Python and JavaScript.
- [Read the ShEx validation results](./shex_validate.md#reading-the-results): the errors have ShExPaths.

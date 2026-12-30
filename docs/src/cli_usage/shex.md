# rudof shex

`rudof shex` reads a [ShEx](https://shex.io/) schema. It shows the schema, converts it to other formats and draws it.

> [!NOTE]
> To validate RDF data with ShEx, use the [`shex-validate`](./shex_validate.md) or [`validate`](./validate.md) command.

The examples use the file `user.shex`:

```shexc
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix schema: <http://schema.org/>

start = @:User

:User {
  schema:name   xsd:string             ;
  schema:knows  @:User               * ;
  :status       [ :Active :Waiting ] ? ;
}
```

The file is in the [examples folder](https://github.com/rudof-project/rudof/tree/master/examples). You can download it:

```sh
curl -o user.shex https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/user.shex
```

The commands use the path `examples/user.shex`. If you download the file, use `user.shex`.

## Show a schema

This command shows the schema:

```sh
rudof shex -s examples/user.shex
```

`--statistics true` also shows the number of shapes, and `--show-dependencies true` shows which shapes refer to other shapes.

## Make sure that a schema is well-formed

A ShEx schema must meet some [requirements](https://shex.io/shex-semantics/index.html#schema-requirements) before validation. For example, a schema with recursive shapes and negations must have no cycles with negative references. In other words, the negation must be stratified. This schema is not stratified:

```shex
prefix :       <http://example.org/>

:S {
    :p NOT @:S +
}
```

rudof reports the error:

```sh
$ rudof shex -s examples/shex/non_stratified.shex
Error: ShEx error: Failed to compile ShEx schema: Schema contains negative cycles in its dependency graph. Found 1 negative cycle(s): [:S]
```

To check a schema without showing it, use [`shex-check`](./shex_check.md).

## Show one shape

Use `-l` to show only one shape. rudof shows how it reads the shape, with the shapes that it extends. After that, it shows the schema:

```sh
$ rudof shex -s examples/shex/figures.shex -l ":ColouredFigure"
# Shape http://example.org/ColouredFigure
  Shape EXTENDS [3] Preds: http://example.org/attr, TripleExpr: RBE [C0], Keys: [http://example.org/attr -> {C0}], conds: [C0 -> @2]  # Triple expressions with extends:
    Current -> RBE [C0], Keys: [http://example.org/attr -> {C0}], conds: [C0 -> @2]
    3 -> RBE [C0], Keys: [http://example.org/coord -> {C0}], conds: [C0 -> @0]
Predicates:
  # Predicates: [http://example.org/coord http://example.org/attr]
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
base <file:///home/alice/schemas/>
:Coord { :x xsd:decimal; :y xsd:decimal }
:Attribute { :name xsd:string; :value . }
:Colour EXTENDS @:Attribute { :scope xsd:string } AND { :name  [ "colour" ] }
ABSTRACT :Figure { :coord @:Coord }
:Circle EXTENDS @:Figure { :attr @:Radius }
:Radius EXTENDS @:Attribute {  } AND { :name  [ "radius" ]; :value xsd:decimal }
:ColouredFigure EXTENDS @:Figure { :attr @:Colour }
:ColouredCircle EXTENDS @:Circle EXTENDS @:ColouredFigure {  }
```

## Convert between ShEx formats

A ShEx schema has several formats. `-r` sets the output format. For example, `shexj` is the JSON format:

```sh
$ rudof shex -s examples/user.shex -r shexj
```

The output is:

```json
{
  "@context": "http://www.w3.org/ns/shex.jsonld",
  "type": "Schema",
  "start": "http://example.org/User",
  "shapes": [
    {
      "type": "ShapeDecl",
      "id": "http://example.org/User",
      "abstract": false,
      "shapeExpr": {
        "type": "Shape",
        "expression": {
          "type": "EachOf",
          "expressions": [
            {
              "type": "TripleConstraint",
              "predicate": "http://schema.org/name",
              "valueExpr": {
                "type": "NodeConstraint",
                "datatype": "http://www.w3.org/2001/XMLSchema#string"
              }
            },
            {
              "type": "TripleConstraint",
              "predicate": "http://schema.org/knows",
              "valueExpr": "http://example.org/User",
              "min": 0,
              "max": -1
            },
            {
              "type": "TripleConstraint",
              "predicate": "http://example.org/status",
              "valueExpr": {
                "type": "NodeConstraint",
                "values": [
                  "http://example.org/Active",
                  "http://example.org/Waiting"
                ]
              },
              "min": 0,
              "max": 1
            }
          ]
        }
      }
    }
  ],
  "prefixmap": {
    "": "http://example.org/",
    "xsd": "http://www.w3.org/2001/XMLSchema#",
    "schema": "http://schema.org/"
  }
}
```

A ShEx schema can also be written as RDF, with the [ShExR](http://shex.io/shex-semantics/#shexr) vocabulary. Use `-r turtle`, `ntriples`, `rdfxml`, `trig`, `n3` or `nquads`:

```sh
$ rudof shex -s examples/person.shex -r turtle
```

```turtle
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sx: <http://www.w3.org/ns/shex#> .
@prefix : <http://example.org/> .
:Address a sx:ShapeDecl ;
	sx:shapeExpr _:2 .
:Person a sx:ShapeDecl ;
	sx:shapeExpr _:4 .
_:1 a sx:Schema ;
	sx:shapes _:b .
...
```

rudof always adds the `sx:` prefix of the ShExR vocabulary. It also keeps the prefixes of the schema: here `:` and `xsd:`, from the `PREFIX` declarations of `examples/person.shex`.

This also works in the shell: `shex examples/person.shex` loads the schema, and then `shex -r turtle` shows it as RDF.

## Loading a ShEx schema from RDF (ShExR)
The other direction also works. `-s`/`--schema` accepts a ShExR file in RDF as input, not only ShExC or ShExJ. Use `-f turtle`, `ntriples`, `rdfxml` or `nquads`. `trig` and `n3` are output formats only:

```sh
$ rudof shex -s examples/person.shexr.ttl -f turtle -r shexc
```

The two directions give back the original schema. Save the RDF of `rudof shex -s examples/person.shex -r turtle` to a file, and load it again with `-f turtle`. This works everywhere rudof loads a ShEx schema:

- The CLI.
- The shell: `shex examples/person.shexr.ttl -f turtle`.
- The `show_shex` and `check_shex` tools of the MCP server.
- The Python bindings: `read_shex(path, format=ShExFormat.Turtle)`.

## ShEx visualization (UML diagrams)
`rudof shex -r svg` (or `-r png`, `-r plantuml`) draws the schema as a UML class diagram. `rudof convert -m shex -x uml -r svg` gives the same diagram (see [convert: From ShEx to UML](./convert.md#from-shex-to-uml)). `shex` is more direct if the schema is already loaded and you do not need the other input formats of `convert`.

```sh
rudof shex -s examples/user.shex -r svg -o user.svg
```

`-r plantuml` writes the PlantUML source instead of an image. Use it to inspect or change the diagram by hand, or to use your own PlantUML installation:

```sh
rudof shex -s examples/user.shex -r plantuml -o user.plantuml
```

`-l`/`--shape-label` scopes the diagram to one shape and its immediate neighbours, same as it does for text output:

```sh
rudof shex -s examples/user.shex -r svg -l :User -o user.svg
```

The default engine is PlantUML. To use Graphviz, add `--viz-engine graphviz`. See [convert: Prerequisites](./convert.md#prerequisites) for the tools that each engine needs, and [convert: Choosing a visualization engine](./convert.md#choosing-a-visualization-engine):

```sh
rudof shex -s examples/user.shex -r svg --viz-engine graphviz -o user.svg
```

This also works in the [shell](./shell.md): `shex examples/user.shex` loads the schema, and then `shex -r svg --viz-engine graphviz -o user.svg` draws it.

The `html` result format writes the UML diagram as an interactive web page. You can drag the classes with the mouse. `--viz-engine` selects `d3` (the default), `cytoscape` or `jointjs`. See [convert: Interactive diagrams](./convert.md#interactive-diagrams):

```sh
rudof shex -s examples/user.shex -r html --viz-engine d3 -o user.html
```

## Validate data

To validate RDF data with the schema, use [`shex-validate`](./shex_validate.md). For example, this command validates the node `:a`:

```sh
$ rudof shex-validate -s examples/user.shex -n :a -l :User examples/user.ttl
╭──────┬───────┬────────┬───────────────────────╮
│ Node │ Shape │ Status │ Summary               │
├──────┼───────┼────────┼───────────────────────┤
│ :a   │ :User │ OK     │ Shape passed :a@:User │
╰──────┴───────┴────────┴───────────────────────╯
```

## Precompile the schema

The format `binary` is a compiled schema. If you validate many times with a large schema, compile it once and use the compiled file:

```sh
# Read the ShExC schema and write the cache.
rudof shex -s examples/user.shex -r binary -o user.ircache

# Read the cache and show it.
rudof shex -f binary -s user.ircache -r internal --statistics true
```

The options `--compile-to` and `--compiled-schema` do the same, and the files are identical:

```sh
rudof shex --schema examples/user.shex --compile-to user.ircache
rudof shex --compiled-schema user.ircache -r internal --statistics true
```

`shex-validate` has the same options:

```sh
rudof shex-validate -s user.ircache -f binary --shapemap examples/user.sm examples/user.ttl
```

With a `binary` schema, you can use `-r internal`, `--statistics` and `--show-dependencies`. The other result formats need the original schema, because the cache does not keep it.

The default result format is `shexc`, so it fails with a `binary` schema. If you need no result, for example to load the cache in the shell, add `--no-show-schema`:

```sh
rudof shex -f binary -s user.ircache --no-show-schema
```

After it writes the cache, rudof prints a short message to stderr:

```
$ rudof shex -s examples/user.shex -r binary -o user.ircache
2 shape(s) saved in user.ircache
```

The number includes `start`, if the schema has it. So it can be one more than the number of shapes in the file.

See the [precompiled ShEx schemas how-to](../guides/precompiled-shex-schemas.md)
for the full workflow.

## Use the loaded schema

`--schema` is optional. In [`rudof shell`](./shell.md), `shex` without it shows the schema that is already loaded.

## Configuration file

`--config-file` (`-c`) passes a [configuration file](../general/configuration.md). The `[shex]` table has the keys for ShEx schemas. For example:

```toml
[shex]
shex_format = "shexc"
base_iri = "http://example.org/"
show_dependencies = true
```

The [configuration reference](../references/config.md#shex--shex-schema-handling) has all the keys.

## Options

```text
$ rudof shex --help
Show information about ShEx schemas

Usage: rudof shex [OPTIONS]

Options:
  -s, --schema <INPUT>            Schema, FILE, URI or - for stdin. If omitted, shows the currently loaded schema
      --compiled-schema <FILE>    Precompiled ShEx SchemaIR cache file, as produced by --compile-to. Loads it directly, skipping parsing, imports and AST-to-IR compilation. Only -r/--result-format internal (plus --statistics/--show-dependencies) can be used with it -- other result formats need the original schema, loaded via --schema.
  -f, --format <FORMAT>           Schema format (ShExC, ShExJ, Turtle, ...), default = ShExC [default: shexc] [possible values: internal, simple, shexc, shexj, json, jsonld, turtle, ntriples, rdfxml, trig, n3, nquads, plantuml, svg, png, html, binary]
  -r, --result-format <FORMAT>    Result schema format [default: shexc] [possible values: internal, simple, shexc, shexj, json, jsonld, turtle, ntriples, rdfxml, trig, n3, nquads, plantuml, svg, png, html, binary]
      --viz-engine <ENGINE>       Visualization engine: plantuml or graphviz for svg and png, d3, cytoscape or jointjs for html [default: plantuml for svg and png, d3 for html] [possible values: plantuml, graphviz, d3, cytoscape, jointjs]
  -l, --shape-label <LABEL>       shape label
  -t, --show-time <BOOL>          Show processing time [possible values: true, false]
      --show-schema               Show the loaded schema (default). Overridden by a later --no-show-schema.
      --no-show-schema            Don't show the loaded schema -- useful with -f binary to load a precompiled schema without also trying (and failing) to render it in the default result format, which needs the original schema. Overridden by a later --show-schema.
      --statistics <BOOL>         Show statistics about the schema [possible values: true, false]
  -b, --base <IRI>                Base IRI
      --reader-mode <MODE>        RDF Reader mode (strict or lax) [default: strict] [possible values: lax, strict]
      --show-dependencies <BOOL>  Show dependencies between shapes [possible values: true, false]
      --compile-to <FILE>         Compile the ShEx schema and write the precompiled SchemaIR cache to FILE.
  -c, --config-file <FILE>        Config file name
  -o, --output-file <FILE>        Output file name, default = terminal
      --force-overwrite           Force overwrite to output file if it already exists
  -h, --help                      Print help
```

## See also

- [`rudof shex-validate`](./shex_validate.md): validate RDF data with the schema.
- [`rudof shex-check`](./shex_check.md): make sure that the schema is well-formed.
- [`rudof shex-path`](./shex_path.md): select parts of the schema.
- [`rudof convert`](./convert.md#from-shex): convert the schema to other languages.
- [ShEx for RDF 1.2](../guides/shex-rdf12.md): triple terms, reifiers and base directions.

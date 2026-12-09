# rudof shex

The command `shex` can be used to obtain information about [ShEx](https://shex.io/) schemas.

> [!NOTE]
> To validate RDF data with ShEx, use the [`shex-validate`](./shex_validate.md) or [`validate`](./validate.md) command.

For executing the examples in this page we assume you have a file called `user.shex` in your folder with the following contents:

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

It is located in the [examples folder](https://github.com/rudof-project/rudof/tree/master/examples) and can directly be downloaded running the following commands:

```sh
curl -o user.shex https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/user.shex
```

## Information about the ShEx schema
You can obtain information about a ShEx schema using the following command:

```sh
rudof shex -s examples/user.shex
```

## Checking if the schema is well formed
A ShEx schema must meet some [requirements](https://shex.io/shex-semantics/index.html#schema-requirements) before validation. For example, a schema with recursive shapes and negations must have no cycles with negative references. In other words, the negation must be stratified. This schema is not stratified:

```shex
prefix :       <http://example.org/>

:S {
    :p NOT @:S +
}
```

If you try to check that schema with rudof, it informs about the error:

```sh
$ rudof shex -s examples/shex/non_stratified.shex
Error: ShEx error: Failed to compile ShEx schema: Schema contains negative cycles in its dependency graph. Found 1 negative cycle(s): [:S]
```

## Obtaining information about a shape
Sometimes, it can be useful to obtain information about a specific shape in a schema:

```
$ rudof shex -s examples/shex/figures.shex -l ":ColouredFigure"
```

## Conversion between ShEx formats
It is possible to use `rudof` to convert between different ShEx formats as:

```sh
$ rudof shex -s examples/user.shex -r shexj
```

the output will be:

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

## ShEx-based validation
It is also possible to use `rudof` to validate ShEx schemas.

As an example, assuming you have the `user.shex` file as in the previous section and the following `user.ttl` file:

and a file called `user.ttl` with the contents:

```turtle
prefix : <http://example.org/>
prefix schema: <http://schema.org/>

:a schema:name  "Alice" ;
   :status      :Active ;
   schema:knows :a, :b  .

:b schema:name  "Bob"    ;
   :status      :Waiting ;
   schema:knows :c       .

:c schema:name  "Carol"  .

:d schema:name  23      .  # Should fail

:e schema:name  "Emily" ;  # Should fail
   schema:knows :d      .
```

The command runs ShEx validation:

```sh
rudof shex-validate --schema user.shex --node :a --shape-label :User user.ttl
╭──────┬───────┬────────┬───────────────────────╮
│ Node │ Shape │ Status │ Summary               │
├──────┼───────┼────────┼───────────────────────┤
│ :a   │ :User │ OK     │ Shape passed :a@:User │
╰──────┴───────┴────────┴───────────────────────╯
```

## Precompiling the schema to a SchemaIR cache
`binary` is a `ShExFormat` like `shexc`, `shexj` or `turtle`. It is the precompiled `SchemaIR` cache. So the usual `-s`, `-f`, `-r` and `-o` options also compile a schema and load a compiled cache. No special options are necessary:

```sh
# Compile: load ShExC, write the compiled cache with -r binary -o.
rudof shex -s examples/user.shex -r binary -o user.ircache

# Load the cache back with -f binary -s, e.g. to inspect it.
rudof shex -f binary -s user.ircache -r internal --statistics true
```

This is equivalent to the dedicated `--compile-to`/`--compiled-schema`
flags, which still work and produce byte-identical caches:

```sh
rudof shex --schema examples/user.shex --compile-to user.ircache
rudof shex --compiled-schema user.ircache -r internal --statistics true
```

`shex-validate` accepts `-f binary` the same way, in addition to its own
`--compiled-schema`/`--compile-to` flags:

```sh
rudof shex-validate -s user.ircache -f binary --shapemap examples/user.sm examples/user.ttl
```

A schema loaded from `binary` supports only `-r internal` as a result format, and `--statistics` and `--show-dependencies`, which read the same `SchemaIR`. The other result formats need the parsed schema (the AST), and the cache does not keep it. For those formats, load the original source with `-s`/`--schema`, or set `-f`/`--schema-format` to a format other than `binary`.

If you need no result, for example to load the cache only for `shex-validate`, add `--no-show-schema`. Otherwise, rudof tries the default `-r shexc` output, which fails for the same reason:

```sh
rudof shex -f binary -s user.ircache --no-show-schema
```

Compiling to a cache (`-r binary -o FILE` or `--compile-to FILE`) prints a
short confirmation to stderr instead of leaving the terminal silent:

```
$ rudof shex -s examples/user.shex -r binary -o user.ircache
2 shape(s) saved in user.ircache
```

The count comes from the compiled `SchemaIR`. It includes `start` if the schema declares it, next to each named shape. So it can be one more than the number of shape declarations in the file.

See the [precompiled ShEx schemas how-to](../guides/precompiled-shex-schemas.md)
for the full compile - validate workflow.

## ShEx command
The general format of the ShEx subcommand is:


`--schema` is optional: a bare `rudof shex` shows the schema already loaded in the current session (relevant inside `rudof shell`).

## ShEx configuration file
The parameter `--config-file`  (`-c` in short form) can be used to pass a configuration file in TOML format.

The fields that it can contain are:

- show_extends (Boolean value): If enabled it shows information about extended shapes
- show_imports (Boolean value): If enabled it shows information about imported schemas
- show_shapes (Boolean value): If enabled it shows information about the shapes in the schema
- show_dependencies (Boolean value): If enabled it shows dependencies between shapes
- show_ir (Boolean value): If enabled it shows the ShEx schema's internal representation
- check_well_formed (Boolean value): If enabled it checks the schema meets the ShEx well-formedness requirements
- shex_format (shexc|shexj|turtle|ntriples|rdfxml|trig|n3|nquads|...): Default ShEx format (it can be overridden with the `--format` option)
- base_iri (IRI): Default base declaration to resolve relative IRIs
- rdf (TOML record): Configuration used when the schema format is RDF, following the structure of the `[rdf]` section

The following TOML file can be an example:

```toml
[shex]
show_extends = true
show_imports = true
shex_format = shexc
```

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

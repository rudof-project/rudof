# Online demo

The [online demo](../demo/index.html) runs rudof in your browser. It converts RDF data and property graphs between formats, validates them with ShEx, SHACL or PG-Schema, and queries RDF data with SPARQL. It runs rudof compiled to WebAssembly, so nothing that you type goes to a server.

## Sections

The demo has three sections. Each section has its own tabs.

### Data

- RDF: enter RDF data in any format, select the output format, and press Convert. The output formats are Turtle, N-Triples, RDF/XML, JSON-LD, TriG, N3, N-Quads and a diagram of the graph. Copy copies the result. Use as input puts the result in the input, to convert it again.
- Property graph: enter a property graph in [YARS-PG](https://github.com/lszeremeta/yarspg) syntax and press Convert. The demo checks it and shows it as YARS-PG (sorted by name) or as JSON.

### Validate

- ShEx: enter the RDF data, the ShEx schema and a shape map, and press Validate. For example, the shape map can be `:alice@:Person`. The shape map `{FOCUS :name _}@:Person` validates every node with a `:name`. The result can be a compact or detailed table, JSON or CSV.
- SHACL: enter the RDF data and the shapes graph, and press Validate. The report can be a table, a one-line summary, or RDF in several formats. The SPARQL engine runs the same validation through SPARQL queries.
- PG-Schema: enter a property graph (in YARS-PG), a PG-Schema and a type map, and press Validate. The type map gives the type of each node or edge, for example `n1: PersonType, e1: KnowsType`. The result is a table with each node or edge, whether it conforms, and why. It can also be the compact, JSON or CSV output of rudof.

The ShEx and SHACL tabs can also convert or draw the schema. Use Convert the schema to:

- ShEx: ShExC, ShExJ, ShExR (Turtle, N-Triples or RDF/XML), a UML class diagram, or a SPARQL query. The query finds the nodes with the properties of the shape. ShExR can also be the input format of the schema.
- SHACL: any RDF format, ShEx (ShExC), or a UML diagram through ShEx. rudof cannot convert some SHACL components to ShEx. The error names them.

### Query

- SPARQL: enter RDF data and a SPARQL query, and press Run query. Examples has one query of each kind. `SELECT` results show as a table, JSON or CSV. `ASK` results show as true or false. The graph of `CONSTRUCT` and `DESCRIBE` shows in any RDF format.

All inputs are text. The demo cannot fetch data, schemas or ShEx `IMPORT`s from the web.

## Diagrams, keys and links

[PlantUML](https://plantuml.com) draws the diagrams in the browser, with the JavaScript package [`@plantuml/core`](https://www.npmjs.com/package/@plantuml/core). The browser loads it with the first diagram. Show PlantUML source shows the text of the diagram. Download SVG saves the image.

Ctrl + Enter runs the tab from any of its inputs. If you change the result format, the demo shows the last result again in the new format.

A link can open a tab, for example `demo/index.html#validate/shacl` or `demo/index.html#query/sparql`.

## Use the package in your pages

The demo uses [`@rudof/rudof`](https://www.npmjs.com/package/@rudof/rudof), the npm package of rudof. You can also use it in other web pages and in Node.js:

```sh
npm install @rudof/rudof
```

```js
import init, { validateShex, validateShacl } from "@rudof/rudof";

await init(); // in browsers: loads the WebAssembly module
const report = validateShex(data, schema, ":alice@:Person");
console.log(report.conforms, report.entries);
```

See [JavaScript and WebAssembly](../library/javascript.md) for more information.

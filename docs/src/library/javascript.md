# JavaScript and WebAssembly

The [`@rudof/rudof`](https://www.npmjs.com/package/@rudof/rudof) package is rudof, a semantic-less tool for the Semantic Web, compiled to WebAssembly. It works in browsers, with bundlers and in Node.js, and it includes TypeScript declarations. Its API follows the [Python package](./python.md). The [online demo](../general/online-demo.md) uses it.

```sh
npm install @rudof/rudof
```

## Example

```js
const { validateShex } = require("@rudof/rudof");
// or: import { validateShex } from "@rudof/rudof";

const data = `
prefix : <http://example.org/>
:alice :name "Alice" ; :age 23 .
:bob   :name "Bob"   ; :age "unknown" .
`;

const schema = `
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :age xsd:integer }
`;

const report = validateShex(data, schema, ":alice@:Person, :bob@:Person");
console.log(report.conforms); // false
for (const e of report.entries) {
  console.log(e.node, e.shape, e.status); // ... bob ... nonconformant
}
```

In browsers, call the `init` function once before the first call. It loads the WebAssembly module:

```js
import init, { validateShex } from "@rudof/rudof";

await init();
```

The package has two kinds of API:

- One-shot functions: `validateShex`, `validateShacl` and `generate` take all their inputs as strings.
- The `Rudof` class keeps a session, with loaded data, schemas, queries and results.

## Limitations

All inputs are strings. Features that need the file system, the network or native tools are not available. Examples are file reads, IRI dereference and image rendering. Remote SPARQL endpoints are available in a separate build, `@rudof/rudof/endpoints`. That build needs a runtime with JSPI (WebAssembly JavaScript Promise Integration), for example Chrome 137 or Node.js 25.

## Documentation

- The [package README](https://www.npmjs.com/package/@rudof/rudof) describes the browser setup, sessions, data generation and remote endpoints.
- The [bindings README](https://github.com/rudof-project/rudof/blob/master/bindings/wasm/README.md) lists all the methods and result types.

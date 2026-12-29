# ShEx tests for RDF 1.2

These are the tests of the proposed extension of ShEx to RDF 1.2. The folder is complete: you do not need the repository shexTest. It has the same layout and the same manifest format, so a test runner for shexTest can use it.

| Folder | Tests | What a processor must do |
|---|---|---|
| `schemas/` | 233 | Parse the `.shex` file. The result must be equal to the ShExJ in the `.json` file. The `.ttl` file has the same schema in ShExR. |
| `validation/` | 620 | Validate the focus node. 301 tests must pass, and 319 must fail. |
| `negativeSyntax/` | 44 | Reject the schema: the syntax is not correct. |
| `negativeStructure/` | 17 | Reject the schema: the syntax is correct, but a rule of ShEx is not satisfied. |

`doc/` has the changes to the ShExC grammar, the complete ShExJ grammar, the JSON-LD context and the ShExR schema.

## How to read a manifest

Each folder has a `manifest.jsonld`, and the same content in `manifest.ttl`. You can read `manifest.jsonld` as plain JSON. The tests are in `@graph[0].entries`. File names are relative to the folder of the manifest.

For a validation test:

- `@type` is `sht:ValidationTest` if the node must conform, and `sht:ValidationFailure` if it must not conform.
- `action.schema` is the ShExC file. Replace `.shex` by `.json` for the ShExJ. Thus, you can test the validator before the parser.
- `action.data` is a file in Turtle 1.2.
- `action.focus` is the focus node, and `action.shape` is the label of the shape.
- 7 tests have `action.map` in place of `focus` and `shape`. It is a JSON file with the shape map. The node in it is a triple term, a literal or an IRI, in the syntax of Turtle (an IRI has no angle brackets).

All the IRIs are absolute, with one exception: `schemas/1dotReifierIMPORTRef.shex` has `IMPORT <1dotReifierImported>`. This is the file `1dotReifierImported.shex` in the same folder.

## A possible order of work

The property `trait` has the features of each test. A test can have several traits.

| Trait | Feature | Schemas | Validation |
|---|---|---|---|
| `TripleTerm` | Triple-term constraints: `<<( S P O )>>`, `TRIPLE` | 69 | 175 |
| `NestedTripleTerm` | A triple term inside a triple term | 6 | 12 |
| `TripleTermValue` | Exact triple terms in value sets | 11 | 21 |
| `ReifiedTriple` | The shorthand `<< S P O ~ R >>` | 14 | 32 |
| `ReifierConstraint` | Reifier blocks: `{\| R \|}` | 76 | 208 |
| `NonAsserted` | `NONASSERTED`, `ASSERTED?`, `CLOSED NONASSERTED`, `CLOSED ALL`, `EXTRA NONASSERTED` | 68 | 194 |
| `Wildcard` | `NONASSERTED . V` | 11 | 30 |
| `BaseDirection` | `rdf:dirLangString`, `[ @ar--rtl ]` | 20 | 57 |
| `Extends` | Combinations with `EXTENDS` | 27 | 73 |
| `Inverse` | Combinations with inverse properties | 29 | 76 |
| `Annotation` | Triple terms in `//` annotations | 8 | 4 |
| `ShapeMap` | Triple terms as the focus node | 3 | 7 |

If your processor does not have `EXTENDS`, skip the traits `Extends` and `Abstract`.

## Notes

- 11 files in `schemas/` come from the existing test suite, because some validation tests use them. They are not in `schemas/manifest.jsonld`.
- For the incoming triples, the tests follow the rule of shex.js: all the incoming triples with a mentioned property must match, or `EXTRA` must permit them.
- All the tests have the status `mf:Proposed`. The syntax is not in the ShEx specification yet.
- The tests are derived from [shexTest](https://github.com/shexSpec/shexTest), commit `1d01117`. `LICENSE` is the licence of that repository.

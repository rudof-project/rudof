# CoShaMo test suite

This test suite has the same structure as the [ShEx test suite](https://github.com/shexSpec/shexTest). `manifest.jsonld` describes the tests. Each test has three files with the same name and the same semantics:

| File | Content |
| --- | --- |
| `<name>.shex` | A ShEx schema. Most of them are copied from the `schemas` folder of the ShEx test suite. |
| `<name>.yaml` | The CoShaMo model. |
| `<name>.ttl` | The SHACL shapes graph. |

The tests `rdf12*` are for the RDF 1.2 extension of ShEx. If SHACL cannot represent a schema, the test has no `.ttl` file. Its entry has the key `obstacle` with a part of the reason.

The model cannot represent the node expressions of SHACL. If the `.ttl` file has them, the entry has the key `fromShaclObstacle` with a part of the error. `tests/conformance` of the `shapes_converter` crate validates data with these files.

## Add a test

1. Add the three files.
2. Add an entry with the name of the test to `manifest.jsonld`.
3. Run `cargo test -p coshamo`.

`tests/conversions.rs` checks every conversion between the three files. `tests/semantics.rs` validates the data of the ShEx test suite with the SHACL files, and expects the results that the ShEx test suite declares.

## License

The `.shex` files are part of the ShEx test suite, except `1class.shex`, `1classRef1.shex` and `rdf12*.shex`. See [`LICENSE-shexTest`](./LICENSE-shexTest).

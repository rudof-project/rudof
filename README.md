<p align="center">
  <img src="docs/src/assets/corp/rudof.svg" alt="rudof" width="300">
</p>

<p align="center">
  <a href="https://crates.io/crates/rudof_cli"><img src="https://img.shields.io/crates/v/rudof_cli.svg?label=crates.io" alt="crates.io"></a>
  <a href="https://pypi.org/project/pyrudof/"><img src="https://img.shields.io/pypi/v/pyrudof" alt="PyPI"></a>
  <a href="https://www.npmjs.com/package/@rudof/rudof"><img src="https://img.shields.io/npm/v/@rudof/rudof" alt="npm"></a>
  <a href="https://hub.docker.com/r/angelip2303/rudof"><img src="https://img.shields.io/docker/v/angelip2303/rudof?sort=semver&label=docker" alt="Docker Hub"></a>
  <a href="https://github.com/rudof-project/rudof/actions/workflows/ci.yml"><img src="https://github.com/rudof-project/rudof/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://rudof-project.github.io/rudof/"><img src="https://img.shields.io/badge/docs-manual-blue" alt="Documentation"></a>
  <a href="https://deps.rs/repo/github/rudof-project/rudof"><img src="https://deps.rs/repo/github/rudof-project/rudof/status.svg" alt="Dependency Status"></a>
  <a href="https://codescene.io/projects/72637"><img src="https://codescene.io/images/analyzed-by-codescene-badge.svg" alt="CodeScene general"></a>
  <a href="https://github.com/pre-commit/pre-commit"><img src="https://img.shields.io/badge/pre--commit-enabled-brightgreen?logo=pre-commit" alt="pre-commit"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License"></a>
</p>

# rudof

rudof is a semantic-less tool for the Semantic Web. It validates and processes knowledge graphs: RDF data and property graphs, and the languages that describe their structure. rudof is written in Rust. You can use it in these forms:

- A command line tool, with an interactive shell.
- A Rust library.
- A Python package and a WebAssembly package.
- An MCP server for AI assistants.

## Features

- RDF and RDF 1.2 data in Turtle, N-Triples, N-Quads, TriG, N3, RDF/XML and JSON-LD: parse, convert, inspect and draw.
- Validation of RDF data with [ShEx](https://shex.io/) and [SHACL](https://www.w3.org/TR/shacl/), on local files or on SPARQL endpoints.
- Validation of property graphs with [PG-Schema](https://arxiv.org/abs/2211.10962).
- SPARQL queries on files and on remote endpoints such as Wikidata, and SPARQL service descriptions.
- Conversion between data modeling languages (between ShEx, SHACL, DCTAP and rdf-config) and from schemas to UML diagrams, HTML pages and SPARQL queries.
- [DCTAP](https://www.dublincore.org/specifications/dctap/) and [rdf-config](https://github.com/dbcls/rdf-config) data models.
- Comparison of schemas, also across languages, and of RDF graphs.
- Generation of synthetic data from ShEx, SHACL and PG-Schema schemas.
- [LinkML](https://linkml.io/)

## Installation

| Channel | Command |
| --- | --- |
| Release binaries (Linux, Windows, macOS) | Download from the [latest release](https://github.com/rudof-project/rudof/releases/latest). |
| Cargo | `cargo install rudof_cli` |
| Debian | `sudo dpkg -i rudof_X.Y.Z_amd64.deb` (from the release), or the [Debian package](https://packages.debian.org/source/sid/rudof). |
| Nix | `nix run github:rudof-project/rudof#rudof -- --help` |
| Docker | `docker run --rm ghcr.io/rudof-project/rudof:latest --help` |
| Python | `pip install pyrudof` |
| JavaScript | `npm install @rudof/rudof` |

The [installation guide](https://rudof-project.github.io/rudof/general/installation.html) has the details for each channel.

## Quick start

The [`examples`](./examples) folder has ShEx schemas, SHACL shapes and RDF data. Validate RDF data with a ShEx schema and a ShapeMap:

```sh
rudof validate examples/user.ttl --schema examples/user.shex --shapemap examples/user.sm
```

Validate RDF data with SHACL shapes:

```sh
rudof shacl-validate examples/book.ttl --shapes examples/simple_shacl.ttl
```

Run a SPARQL query:

```sh
rudof query examples/user.ttl --query examples/user.sparql
```

Run `rudof --help` for the list of commands. The [quick start](https://rudof-project.github.io/rudof/general/getting-started.html) of the manual has a full walkthrough.

## Documentation

- [User manual](https://rudof-project.github.io/rudof/): installation, guides and the [CLI reference](https://rudof-project.github.io/rudof/cli_usage/index.html).
- [Online demo](https://rudof-project.github.io/rudof/demo/index.html): rudof in the browser.
- [Rust library guide](https://rudof-project.github.io/rudof/library/rust.html) and the [API reference](https://docs.rs/rudof_lib).
- [Python documentation](https://pyrudof.readthedocs.io) and [Jupyter tutorials](https://rudof-project.github.io/tutorials).
- [FAQ](https://rudof-project.github.io/rudof/references/faq.html) and [publications](https://rudof-project.github.io/rudof/references/publications.html).

## Crates

The workspace publishes these crates to crates.io. The README of each crate describes its purpose and internals.

| Crate | Purpose |
| --- | --- |
| [`rudof_cli`](./rudof_cli) | The `rudof` command line tool. |
| [`rudof_lib`](./rudof_lib) | The main library. It gives one entry point to all the features. |
| [`rudof_mcp`](./rudof_mcp) | The Model Context Protocol (MCP) server. |
| [`rudof_rdf`](./rudof_rdf) | RDF model, parsers, serializers, SPARQL endpoints and backends. |
| [`rudof_rdf_sink`](./rudof_rdf_sink) | Destinations for the RDF triples that rudof produces. |
| [`rudof_iri`](./rudof_iri) | IRI types. |
| [`prefixmap`](./prefixmap) | Prefix maps. |
| [`shex_ast`](./shex_ast) | ShEx abstract syntax, ShExC and ShExJ parsers, and ShapeMaps. |
| [`shex_validation`](./shex_validation) | ShEx validation. |
| [`shape_path`](./shape_path) | ShExPath. |
| [`rbe`](./rbe) | Regular bag expressions. |
| [`shacl`](./shacl) | SHACL validation. |
| [`dctap`](./dctap) | DCTAP profiles. |
| [`pgschema`](./pgschema) | PG-Schema and property graph validation. |
| [`rdf_config`](./rdf_config) | rdf-config documents. |
| [`mie`](./mie) | MIE documents. |
| [`shapes_converter`](./shapes_converter) | Conversion between shape languages, and to UML, HTML and SPARQL. |
| [`coshamo`](./coshamo) | CoShaMo, a common model for ShEx and SHACL. |
| [`shapes_comparator`](./shapes_comparator) | Comparison of shapes. |
| [`sparql_service`](./sparql_service) | SPARQL service descriptions and the query processor. |
| [`rudof_generate`](./rudof_generate) | Synthetic data generation. |
| [`rudof_config`](./rudof_config) | The TOML configuration layer. |
| [`rudof_viz`](./rudof_viz) | Visualization primitives. |
| [`rudof_typing`](./rudof_typing) | The typing cache of the validators. |
| [`rudof_earl`](./rudof_earl) | EARL reports. |

The bindings are in [`bindings/`](./bindings): [Python](./bindings/python) (`pyrudof`), [WebAssembly](./bindings/wasm) (`@rudof/rudof`) and [Emacs](./bindings/emacs).

> [!NOTE]
> Since version 0.2.17, all rudof crates have the same version number. If you use several rudof crates, use the same version for all of them.

> [!WARNING]
> Do not use the versions from 0.2.19 to 0.3.0. Problems in the release pipeline affected them: some of these versions do not work as expected, and some were not published.

## Testing

Run all the commands in the root folder of the repository. The test suites are git submodules, so download them first:

```sh
git submodule update --init --recursive
```

The [testing page](https://rudof-project.github.io/rudof/references/testing.html) of the manual describes more options.

### How to test

Run all the tests:

```sh
cargo test --workspace
```

This command also builds the Python bindings, so it needs Python 3.10 or later. To skip them, exclude their crate:

```sh
cargo test --workspace --exclude pyrudof
```

To run the tests of one crate, use its name:

```sh
cargo test -p shacl
```

### SHACL test-suite

Run the [W3C test suite of SHACL 1.2](https://github.com/w3c/data-shapes) and show a summary:

```sh
cargo run -p shacl_testsuite
```

Write the implementation report for the W3C, in EARL:

```sh
cargo run -p shacl_testsuite -- -p earl -o rudof-shacl12-earl.ttl
```

The [README of `shacl_testsuite`](./shacl_testsuite) describes all the options.

### ShEx test-suite

Run the validation tests of the [ShEx test suite](https://github.com/shexSpec/shexTest) and show the failed tests:

```sh
cargo run -p shex_testsuite -- -p failed
```

The [README of `shex_testsuite`](./shex_testsuite) describes the other tests and all the options.

### SPARQL-RL test-suite

Run the [W3C test suite of SPARQL 1.2 RL](https://github.com/w3c/data-shapes/tree/gh-pages/shacl12-test-suite/tests/sparql-rl), the SPARQL rule language, and show a summary:

```sh
cargo run -p srl_testsuite
```

Write the implementation report for the W3C, in EARL:

```sh
cargo run -p srl_testsuite -- -p earl -o rudof-sparql-rl-earl.ttl
```

The [README of `srl_testsuite`](./srl_testsuite) describes all the options.

## Contributing

Contributions are welcome. [CONTRIBUTING.md](./CONTRIBUTING.md) explains how to set up a development environment, run the tests and send a pull request. The [Code of Conduct](./CODE_OF_CONDUCT.md) applies to all participation, and [GOVERNANCE.md](./GOVERNANCE.md) explains how the project makes decisions. To report a vulnerability, read [SECURITY.md](./SECURITY.md).

For questions, use [GitHub Discussions](https://github.com/rudof-project/rudof/discussions). To report a bug, open an [issue](https://github.com/rudof-project/rudof/issues).

## Contributors

<!-- ALL-CONTRIBUTORS-LIST:START - Do not remove or modify this section -->
<!-- prettier-ignore-start -->
<!-- markdownlint-disable -->

<!-- markdownlint-restore -->
<!-- prettier-ignore-end -->

<!-- ALL-CONTRIBUTORS-LIST:END -->

The [manual](https://rudof-project.github.io/rudof/#contributors) lists the main contributors, funders and adopters. The [contributors graph](https://github.com/rudof-project/rudof/graphs/contributors) has the full list.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

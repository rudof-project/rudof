# Architecture

This page describes how the rudof workspace is organized. It is for contributors. User documentation is at <https://rudof-project.github.io/rudof/>.

## Scope

rudof is a tool for people who work with:

- RDF data, from files or from SPARQL endpoints.
- RDF data models: shapes and schemas in ShEx, SHACL, DCTAP, PG-Schema and rdf-config.
- Tasks on that data: get information, validate data, validate data models, and convert between data formats and data models.

These topics are out of scope at the moment:

- Ontologies and OWL reasoning.
- Rules and inference.
- RDF triple stores. [Oxigraph](https://github.com/oxigraph/oxigraph) already covers this in Rust.

The project can change this decision later. For example, a combination of validation and inference is a possible future topic.

## Crates

Each crate has a README with its purpose, usage and internals. crates.io shows that README as the crate home page, and docs.rs has the API reference.

| Crate | Purpose |
| --- | --- |
| [`rudof_cli`](../rudof_cli) | The `rudof` command line tool. |
| [`rudof_lib`](../rudof_lib) | The main library. It gives one entry point to all the features. |
| [`rudof_mcp`](../rudof_mcp) | The Model Context Protocol (MCP) server. |
| [`rudof_rdf`](../rudof_rdf) | The RDF model, parsers, serializers, SPARQL endpoints and backends. |
| [`rudof_rdf_sink`](../rudof_rdf_sink) | Destinations for the RDF triples that rudof produces. |
| [`rudof_rl`](../rudof_rl) | The SPARQL 1.2 RL rule language: parser, AST, internal representation and inference engine. |
| [`rudof_iri`](../rudof_iri) | IRI types and dereferencing. |
| [`prefixmap`](../prefixmap) | Prefix maps and qualified names. |
| [`rudof_config`](../rudof_config) | The shared TOML configuration layer. |
| [`rudof_viz`](../rudof_viz) | Visualization primitives with PlantUML and Graphviz backends. |
| [`rudof_typing`](../rudof_typing) | The node and shape typing cache that the validators share. |
| [`rudof_earl`](../rudof_earl) | EARL (Evaluation and Report Language) reports. |
| [`rudof_generate`](../rudof_generate) | Synthetic RDF data generation from ShEx and SHACL. |
| [`shex_ast`](../shex_ast) | The ShEx abstract syntax, ShExC and ShExJ parsers, ShapeMaps and the internal representation. |
| [`shex_validation`](../shex_validation) | ShEx validation. |
| [`shape_path`](../shape_path) | ShExPath, a path language for ShEx schemas. |
| [`rbe`](../rbe) | Regular bag expressions, the matching engine for ShEx. |
| [`shacl`](../shacl) | The SHACL abstract syntax, internal representation and validator. |
| [`dctap`](../dctap) | DCTAP (Dublin Core Tabular Application Profiles). |
| [`pgschema`](../pgschema) | PG-Schema and property graph validation. |
| [`rdf_config`](../rdf_config) | rdf-config documents. |
| [`mie`](../mie) | MIE documents. |
| [`shapes_converter`](../shapes_converter) | Conversions between shape languages. |
| [`coshamo`](../coshamo) | CoShaMo, the Common Shapes Model, and its conversions from and to ShEx, SHACL, DCTAP and rdf-config. |
| [`shapes_comparator`](../shapes_comparator) | Comparison of shapes, also across languages. |
| [`sparql_service`](../sparql_service) | SPARQL service descriptions and the query processor. |
| [`rudof_microdata`](../rudof_microdata) | RDF extraction from HTML microdata. |
| [`rudof_rdfa`](../rudof_rdfa) | RDF extraction from RDFa in HTML. |
| [`rudof_jsonld`](../rudof_jsonld) | RDF extraction from the JSON-LD script elements of HTML. |

Crates that are not published to crates.io:

| Crate | Purpose |
| --- | --- |
| [`bindings/python`](../bindings/python) | The `pyrudof` Python package, published to PyPI. |
| [`bindings/wasm`](../bindings/wasm) | The `@rudof/rudof` WebAssembly package, published to npm. |
| [`bindings/emacs`](../bindings/emacs) | An Emacs dynamic module. |
| [`shex_testsuite`](../shex_testsuite), [`shacl_testsuite`](../shacl_testsuite), [`srl_testsuite`](../srl_testsuite), [`rbe_testsuite`](../rbe_testsuite) | Test suite runners. |
| [`benchmarks`](../benchmarks) | Performance benchmarks. |

## Dependency graph

The graph shows the main internal dependencies. Arrows point from a crate to a crate that it uses.

```mermaid
graph TD;
 rudof_cli --> rudof_lib;
 rudof_cli --> rudof_mcp;
 rudof_mcp --> rudof_lib;
 rudof_lib --> shex_validation;
 rudof_lib --> shacl;
 rudof_lib --> pgschema;
 rudof_lib --> dctap;
 rudof_lib --> rdf_config;
 rudof_lib --> rudof_generate;
 rudof_lib --> shapes_comparator;
 rudof_lib --> shapes_converter;
 rudof_lib --> rudof_config;
 rudof_lib --> rudof_microdata;
 rudof_lib --> rudof_rdfa;
 rudof_lib --> rudof_jsonld;
 rudof_generate --> shacl;
 rudof_generate --> shex_ast;
 rudof_generate --> pgschema;
 shapes_converter --> coshamo;
 shapes_converter --> shacl;
 shapes_converter --> shex_validation;
 shapes_converter --> dctap;
 shapes_converter --> rudof_viz;
 shapes_comparator --> coshamo;
 shapes_comparator --> shacl;
 shapes_comparator --> shex_ast;
 coshamo --> shacl;
 coshamo --> shex_ast;
 coshamo --> dctap;
 coshamo --> rdf_config;
 shex_validation --> shex_ast;
 shex_validation --> rbe;
 shex_validation --> shape_path;
 shex_validation --> rudof_typing;
 shex_validation --> rudof_rdf_sink;
 shex_ast --> rbe;
 shex_ast --> shape_path;
 shex_ast --> rudof_rdf;
 shacl --> rudof_rdf;
 shacl --> rudof_rdf_sink;
 shacl --> rudof_typing;
 shacl --> sparql_service;
 sparql_service --> rudof_rdf;
 rudof_microdata --> rudof_rdf;
 rudof_rdfa --> rudof_rdf;
 rudof_jsonld --> rudof_rdf;
 rudof_rdf_sink --> rudof_rdf;
 rudof_rl --> rudof_rdf;
 rudof_rl --> rudof_rdf_sink;
 rudof_earl --> rudof_rdf;
 rudof_rdf --> rudof_viz;
 rudof_rdf --> prefixmap;
 rudof_rdf --> rudof_config;
 mie --> rudof_iri;
 dctap --> prefixmap;
 shape_path --> prefixmap;
 prefixmap --> rudof_iri;
```

## Design documents

- [Feasibility model](./shex/feasibility-model.md): the design of ShEx `EXTENDS` and partition search.
- [Architecture Decision Records](https://github.com/rudof-project/rudof/wiki#architectural-decision-records), in the project wiki.

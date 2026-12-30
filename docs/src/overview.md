# Introduction

rudof is a semantic-less tool for the Semantic Web. It describes, validates and processes knowledge graphs: RDF data and property graphs, and the main languages that describe their structure.

| Area | Supported standards |
| --- | --- |
| Data | [RDF](https://www.w3.org/RDF/) and [RDF 1.2](https://www.w3.org/TR/rdf12-concepts/) in Turtle, N-Triples, N-Quads, TriG, N3, RDF/XML and JSON-LD. RDF in HTML pages, as microdata, RDFa or JSON-LD. [Property graphs](https://en.wikipedia.org/wiki/Property_graph) in [YARS-PG](https://github.com/lszeremeta/yarspg) syntax. |
| Queries | [SPARQL 1.1](https://www.w3.org/TR/sparql11-query/) and [SPARQL 1.2](https://www.w3.org/TR/sparql12-query/), on local data or remote endpoints such as Wikidata. |
| Rules | [SPARQL 1.2 RL](https://www.w3.org/TR/sparql12-rl/) and [SHACL 1.2 inference rules](https://www.w3.org/TR/shacl12-rules/). |
| RDF validation | [ShEx](https://shex.io/) and [SHACL](https://www.w3.org/TR/shacl/). |
| Data models | [DCTAP](https://www.dublincore.org/specifications/dctap/), [rdf-config](https://github.com/dbcls/rdf-config) and [SPARQL service descriptions](https://www.w3.org/TR/sparql12-service-description/). |
| Property graph schemas | [PG-Schema](https://arxiv.org/abs/2211.10962) with property constraints. |

With rudof you can:

- Inspect RDF data and the neighborhood of its nodes.
- Validate RDF data with ShEx or SHACL, and property graphs with PG-Schema.
- Run SPARQL queries on files or on SPARQL endpoints.
- [Infer new triples](./cli_usage/infer.md) with rules.
- [Convert](./cli_usage/convert.md) between ShEx, SHACL, DCTAP and rdf-config, in all directions.
- Create UML diagrams and HTML pages from schemas.
- Compare schemas, also across languages.
- Validate and convert the [new features of RDF 1.2](./guides/rdf12.md): triple terms, reifiers and base directions.
- Generate synthetic data from a schema.

## Ways to use rudof

| Interface | Description |
| --- | --- |
| [Command line](./cli_usage/index.md) | The `rudof` binary for Linux, Windows and macOS. |
| [Interactive shell](./cli_usage/shell.md) | A session where data and schemas stay loaded between commands. |
| [Online demo](./general/online-demo.md) | rudof in the browser, with no installation. |
| [Rust](./library/rust.md) | The `rudof_lib` crate and the other rudof crates. |
| [Python](./library/python.md) | The `pyrudof` package. |
| [JavaScript](./library/javascript.md) | The `@rudof/rudof` WebAssembly package for browsers and Node.js. |
| [MCP server](./cli_usage/mcp.md) | A Model Context Protocol server for AI assistants. |

## Where to start

1. [Install rudof](./general/installation.md).
2. Follow the [quick start](./general/getting-started.md).
3. Read the [CLI reference](./cli_usage/index.md) for the command that you need.

For questions, use [GitHub Discussions](https://github.com/rudof-project/rudof/discussions). To report a bug or request a feature, open an [issue](https://github.com/rudof-project/rudof/issues). The [FAQ](./references/faq.md) answers common questions.

## Contributors

- [Jose Emilio Labra Gayo](https://labra.weso.es/)
- [Samuel Bustamante Larriet](https://github.com/samuel-bustamante)
- [Álvaro García Fernández](https://algarferx.dev/)
- [Ángel Iglesias Préstamo](http://angelip2303.github.io/)
- [Diego Martín Fernández](https://github.com/DiegoMfer)
- [Marc-Antoine Arnaud](https://luminvent.com/)
- [Jonas Smedegaard](http://dr.jones.dk/blog/)
- [Full list of contributors](https://github.com/rudof-project/rudof/graphs/contributors)

To contribute, read the [contributing guide](https://github.com/rudof-project/rudof/blob/master/CONTRIBUTING.md).

## Funding and sponsors

These institutions funded parts of the project:

- [WESO (WEb Semantics Oviedo)](https://www.weso.es/), the research group at the [University of Oviedo](https://www.uniovi.es/), Spain. Most contributors are part of this group, and it drives the main features of rudof.
- The [United States Department of Agriculture (USDA)](https://www.usda.gov/).
- The [Spanish Research Agency](https://www.aei.gob.es/), through the project ANGLIRU: Applying kNowledge Graphs for research Data Interoperability and Reusability (code MCI-21-PID2020-117912RB-C21).
- The [Database Center for Life Science](https://dbcls.rois.ac.jp/index-en.html), Japan. It funded the attendance at several BioHackathons and RDF Summits, where some ideas of rudof and its logo started.

To support the project, contact [Jose E. Labra Gayo](https://labra.weso.es/).

## Adopters

- [WESO](https://www.weso.es/).
- The [USDA](https://www.usda.gov/) uses rudof, through a cooperative agreement with WESO, to develop data shapes for the [National Agricultural Library Thesaurus Concept Space](https://lod.nal.usda.gov/en/).
- [Luminvent](https://luminvent.com/) uses rudof to validate RDF from Rust code.

If you use rudof and want to be on this list, contact us or open a pull request.

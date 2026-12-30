# Rust

rudof is a set of Rust crates. Most programs need only [`rudof_lib`](https://crates.io/crates/rudof_lib). It gives one entry point, the `Rudof` struct, to all the features of the command line tool.

## Installation

```sh
cargo add rudof_lib
```

RDF data, ShEx, SHACL and SPARQL are always available. The other subsystems are Cargo features, so that you can make smaller builds, for example for WebAssembly. The [`rudof_lib` README](https://crates.io/crates/rudof_lib) lists the features.

## How the API works

Each operation starts with a method call on a `Rudof` instance. The method returns a builder for the operation. You chain options on the builder, and then call `.execute()`.

```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{InputSpec, ShExFormat, ResultShExValidationFormat};
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());

let data = vec![InputSpec::from_str(r#"
    prefix : <http://example.org/>
    :alice :name "Alice" .
"#)?];
rudof.load_data().with_data(&data).execute()?;

let schema = InputSpec::from_str(r#"
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>
    :Person { :name xsd:string }
"#)?;
rudof.load_shex_schema(&schema).with_shex_schema_format(&ShExFormat::ShExC).execute()?;

let shapemap = InputSpec::from_str("<http://example.org/alice>@<http://example.org/Person>")?;
rudof.load_shapemap(&shapemap).execute()?;
rudof.validate_shex().execute()?;

rudof.serialize_shex_validation_results(&mut std::io::stdout())
    .with_result_shex_validation_format(&ResultShExValidationFormat::Compact)
    .execute()?;
```

An `InputSpec` is inline content, a file path or a URL.

## Topics

| Page | Content |
| --- | --- |
| [Core and session state](./rust/core.md) | Create a `Rudof` instance, change the configuration, reset the state. |
| [Data](./rust/data.md) | Load, inspect, change, stage and compare RDF data. Endpoints and service descriptions. |
| [ShEx](./rust/shex.md) | Validate with ShEx. ShExPath, precompiled schemas and external shapes. |
| [SHACL](./rust/shacl.md) | Validate with SHACL. |
| [Property graphs](./rust/property-graphs.md) | PG-Schema validation and the embedded property graph database. |
| [SPARQL queries](./rust/query.md) | Run SPARQL queries. |
| [Rules and inference](./rust/rules.md) | Infer RDF triples with SPARQL 1.2 RL rules and SHACL 1.2 inference rules. |
| [Conversion and comparison](./rust/conversion.md) | Convert and compare schemas. DCTAP and rdf-config. |
| [Data generation and materialization](./rust/generation.md) | Generate synthetic data, and build RDF from Map semantic actions. |
| [Low-level RDF](./rust/rdf.md) | The `rudof_rdf` traits, backends and parser combinators. |

## Crates

All crates are on crates.io, and their API reference is on docs.rs. The README of each crate, which crates.io shows, describes its purpose and internals.

| Crate | Purpose |
| --- | --- |
| [`rudof_lib`](https://crates.io/crates/rudof_lib) | The main library. Use it first. |
| [`rudof_rdf`](https://crates.io/crates/rudof_rdf) | RDF model, parsers, serializers, SPARQL endpoints and backends. |
| [`rudof_rdf_sink`](https://crates.io/crates/rudof_rdf_sink) | Destinations for the RDF triples that rudof produces. |
| [`rudof_microdata`](https://crates.io/crates/rudof_microdata) | RDF from the microdata of HTML pages. |
| [`rudof_rdfa`](https://crates.io/crates/rudof_rdfa) | RDF from the RDFa of HTML pages. |
| [`rudof_jsonld`](https://crates.io/crates/rudof_jsonld) | RDF from the JSON-LD in HTML pages. |
| [`rudof_rl`](https://crates.io/crates/rudof_rl) | SPARQL 1.2 RL rules and inference. |
| [`rudof_iri`](https://crates.io/crates/rudof_iri) | IRI types. |
| [`prefixmap`](https://crates.io/crates/prefixmap) | Prefix maps. |
| [`shex_ast`](https://crates.io/crates/shex_ast) | ShEx abstract syntax, parsers and ShapeMaps. |
| [`shex_validation`](https://crates.io/crates/shex_validation) | ShEx validation. |
| [`shape_path`](https://crates.io/crates/shape_path) | ShExPath. |
| [`rbe`](https://crates.io/crates/rbe) | Regular bag expressions. |
| [`shacl`](https://crates.io/crates/shacl) | SHACL validation. |
| [`dctap`](https://crates.io/crates/dctap) | DCTAP profiles. |
| [`pgschema`](https://crates.io/crates/pgschema) | PG-Schema and property graph validation. |
| [`rdf_config`](https://crates.io/crates/rdf_config) | rdf-config documents. |
| [`mie`](https://crates.io/crates/mie) | MIE documents. |
| [`shapes_converter`](https://crates.io/crates/shapes_converter) | Conversion between shape languages. |
| [`coshamo`](https://crates.io/crates/coshamo) | CoShaMo, a common model for ShEx, SHACL, DCTAP and rdf-config. |
| [`shapes_comparator`](https://crates.io/crates/shapes_comparator) | Comparison of shapes. |
| [`sparql_service`](https://crates.io/crates/sparql_service) | SPARQL service descriptions and the query processor. |
| [`rudof_generate`](https://crates.io/crates/rudof_generate) | Synthetic data generation. |
| [`rudof_mcp`](https://crates.io/crates/rudof_mcp) | The MCP server. |
| [`rudof_config`](https://crates.io/crates/rudof_config) | The TOML configuration layer. |
| [`rudof_viz`](https://crates.io/crates/rudof_viz) | Visualization primitives. |
| [`rudof_typing`](https://crates.io/crates/rudof_typing) | The typing cache of the validators. |
| [`rudof_earl`](https://crates.io/crates/rudof_earl) | EARL reports. |

Since version 0.2.17, all rudof crates have the same version number. If you use several rudof crates, use the same version for all of them.

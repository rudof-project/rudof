# pgschema

[![crates.io](https://img.shields.io/crates/v/pgschema.svg)](https://crates.io/crates/pgschema)
[![docs.rs](https://img.shields.io/docsrs/pgschema)](https://docs.rs/pgschema)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.16744091.svg)](https://doi.org/10.5281/zenodo.16744091)

A prototype of [PG-Schema](https://dl.acm.org/doi/10.1145/3589778) with property constraints (PG-Schema-PC). PG-Schema describes the node and edge types of a property graph. The property constraints extension adds structural, cardinality and range constraints on property sets. The crate parses property graphs and PG-Schemas, and validates a property graph against a schema.

This implementation is a reference interpreter for the abstract grammar and semantics of the PG-Schema-PC paper. It is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add pgschema
```

## Usage

The `rudof pgschema-validate` command validates property graph data. It needs three inputs:

- A property graph (`.pg`).
- A PG-Schema (`.pgs`).
- A type map (`.map`) that assigns types to nodes.

Data, `basic.pg`:

```text
(n1 {Person} [ name: "Alice" ])
(n2_wrong {Person} [ name: 25 ])
```

Schema, `basic.pgs`:

```text
CREATE NODE TYPE (PersonType :Person {
  name: STRING
})
```

Type map, `basic.map`:

```text
n1: PersonType,
n2_wrong: PersonType
```

Validate the data:

```sh
rudof pgschema-validate basic.pg --schema basic.pgs --typemap basic.map
```

The [`tests`](https://github.com/rudof-project/rudof/tree/master/pgschema/tests) folder has more examples. Each example has a graph, a schema, a type map and the expected result (`.result_map`). The [pgschema-validate page](https://rudof-project.github.io/rudof/cli_usage/pgschema_validate.html) of the user manual describes the command options.

## Documentation

See the [API reference](https://docs.rs/pgschema) for all public types and functions.

Related resources:

- [Railroad diagrams](https://domel.github.io/pg-schema-pc/rr-diagrams.html) of the grammar.
- The [grammar repository](https://github.com/domel/pg-schema-pc).

## Citing

To cite this software or its formalism in academic work, use the metadata in [`CITATION.cff`](https://github.com/rudof-project/rudof/blob/master/pgschema/CITATION.cff).

## License

Licensed under the [MIT license](https://github.com/rudof-project/rudof/blob/master/pgschema/LICENSE).

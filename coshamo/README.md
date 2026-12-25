# coshamo

[![crates.io](https://img.shields.io/crates/v/coshamo.svg)](https://crates.io/crates/coshamo)
[![docs.rs](https://img.shields.io/docsrs/coshamo)](https://docs.rs/coshamo)

CoShaMo, the Common Shapes Model, is one data model for ShEx schemas and SHACL shapes graphs. The crate converts ShEx and SHACL to CoShaMo, and CoShaMo to ShEx and SHACL.

This crate is part of [rudof](https://github.com/rudof-project/rudof). It is a prototype, and its API can change.

## Installation

```sh
cargo add coshamo
```

## Usage

CoShaMo has a YAML syntax. This example converts a model to ShEx and back:

```rust
use coshamo::{CoShaMo, ShEx2CoShaMo, coshamo2shex};

let coshamo = CoShaMo::from_yaml(r#"
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    properties:
      ex:name: { datatype: xsd:string }
      ex:homepage: { nodeKind: IRI, card: 0..1 }
      ex:knows: { shape: ex:Person, card: 0..* }
"#)?;

let shex = coshamo2shex(&coshamo)?;
let again = ShEx2CoShaMo::default().convert(&shex)?;
assert_eq!(again.shapes(), coshamo.shapes());
# Ok::<(), coshamo::CoShaMoError>(())
```

| Item | Purpose |
| --- | --- |
| `CoShaMo` | The model: shapes by label. `from_yaml` and `to_yaml` read and write it. |
| `Shape`, `Property`, `ValueConstraint`, `Cardinality` | The parts of a model. |
| `ShEx2CoShaMo`, `CoShaMo2ShEx`, `coshamo2shex` | The conversions from and to ShEx. |
| `Shacl2CoShaMo`, `coshamo2shacl` | The conversions from and to SHACL. |
| `ConversionOptions` | The options of the conversions to CoShaMo. |

## The YAML syntax

The document has two keys, `prefixes` and `shapes`. A name is `prefix:local`, `<iri>` or, for shapes, `_:id`. Each shape has these keys:

| Key | Value | ShEx | SHACL |
| --- | --- | --- | --- |
| `properties` | A mapping from predicates to constraints | Triple constraints | `sh:property` |
| `closed` | `true` or `false` | `CLOSED` | `sh:closed` |
| `targetClass` | A class or a list of classes | Only with `CoShaMo2ShEx::with_target_class_constraints` | `sh:targetClass` |

Each property has these keys:

| Key | Value | ShEx | SHACL |
| --- | --- | --- | --- |
| `datatype` | A datatype | `xsd:string` | `sh:datatype` |
| `nodeKind` | `IRI`, `BNode`, `Literal`, `NonLiteral`, `BNodeOrLiteral` or `IRIOrLiteral` | `IRI`, `BNODE`, `LITERAL`, `NONLITERAL` | `sh:nodeKind` |
| `class` | A class | `EXTRA a { a [ ex:Person ] }` | `sh:class` |
| `shape` | The label of a shape | `@ex:Person` | `sh:node` |
| `card` | `n`, `min..max` or `min..*` | `{n}`, `{min,max}`, `{min,*}` | `sh:minCount`, `sh:maxCount` |

A property can have several constraints, and its values must conform to all of them. The value of `datatype`, `nodeKind`, `class` and `shape` can also be a list. The default cardinality is `1`, as in ShEx. In SHACL, the default is `0..*`.

## Unsupported features

The model does not cover all of ShEx and SHACL yet. By default, a conversion returns `CoShaMoError::NotImplemented` for a feature that it cannot represent. The SHACL parser of rudof ignores `sh:group`, so CoShaMo cannot report it.

`ConversionOptions::with_lossy` skips the features that do not hide a property or its value constraint, such as facets or annotations. [`shapes_comparator`](https://crates.io/crates/shapes_comparator) uses this option.

`ConversionOptions::with_conformance_only` skips only the features that do not change which nodes conform to a shape, such as `start`, targets, annotations and messages. [`shapes_converter`](https://crates.io/crates/shapes_converter) uses this option.

`sh:class` also accepts the instances of the subclasses of a class. The ShEx constraint accepts only its direct instances, because ShEx does not use `rdfs:subClassOf`.

These features are not supported yet:

- `EXTRA` on other predicates, qualified value shapes and inverse or complex paths.
- Value sets and facets.
- `OR` and `NOT` in ShEx, `sh:or`, `sh:and`, `sh:xone` and `sh:not` in SHACL.
- `OneOf` and several triple constraints on the same predicate.
- Other targets, `start`, imports, annotations, messages and semantic actions.

## Tests

[`tests/suite`](https://github.com/rudof-project/rudof/tree/master/coshamo/tests/suite) has a manifest and a set of tests. Each test has a ShEx schema, a CoShaMo model and a SHACL shapes graph with the same semantics.

## Documentation

See the [API reference](https://docs.rs/coshamo) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

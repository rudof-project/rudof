# coshamo

[![crates.io](https://img.shields.io/crates/v/coshamo.svg)](https://crates.io/crates/coshamo)
[![docs.rs](https://img.shields.io/docsrs/coshamo)](https://docs.rs/coshamo)

CoShaMo, the Common Shapes Model, is one data model for ShEx schemas, SHACL shapes graphs, [DCTAP](https://www.dublincore.org/specifications/dctap/) profiles and [rdf-config](https://github.com/dbcls/rdf-config) models. The crate converts each of them to CoShaMo, and CoShaMo to each of them.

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
| `Shape`, `Path`, `Property`, `TripleExpr`, `ValueConstraint`, `SetConstraint`, `Cardinality` | The parts of a model. |
| `TripleTerm`, `ReifierBlock`, `NonAsserted`, `TripleValue` | The parts of a model for [RDF 1.2](#rdf-12). |
| `ShEx2CoShaMo`, `CoShaMo2ShEx`, `coshamo2shex` | The conversions from and to ShEx. |
| `Shacl2CoShaMo`, `coshamo2shacl` | The conversions from and to SHACL. |
| `Dctap2CoShaMo`, `coshamo2dctap` | The conversions from and to DCTAP. They need the feature `dctap`, which is on by default. |
| `RdfConfig2CoShaMo`, `coshamo2rdf_config` | The conversions from and to rdf-config. They need the feature `rdf-config`, which is on by default. |
| `CoShaMo::shacl_obstacles`, `CoShaMo::shex_obstacles`, `CoShaMo::dctap_obstacles`, `CoShaMo::rdf_config_obstacles` | What has no conversion to a language, and why. |
| `Annotations` | The labels, comments and other annotations of a shape or a property. |
| `ConversionOptions` | The options of the conversions to CoShaMo. |

## The YAML syntax

The document has the keys `prefixes`, `shapes` and [`start`](#the-start-shape). A name is `prefix:local`, `<iri>` or, for shapes, `_:id`. Each shape has these keys:

| Key | Value | ShEx | SHACL |
| --- | --- | --- | --- |
| `properties` | A mapping from paths to constraints | Triple constraints | `sh:property` |
| `expressions` | A list of triple expressions | Several triple constraints on a predicate, `\|` and groups | `sh:qualifiedValueShape`, `sh:hasValue`, `sh:or` |
| `order` | A list of paths. See [The order](#the-order) | The order of the triple constraints | `sh:order` |
| `closed` | `true` or `false`. See also [RDF 1.2](#rdf-12) | `CLOSED` | `sh:closed` |
| `targetClass` | A class or a list of classes | Only with `CoShaMo2ShEx::with_target_class_constraints` | `sh:targetClass` |
| `extends` | The label of a shape or a list of labels | `EXTENDS @ex:Person` | `sh:node`, if the shapes have different predicates |
| `label`, `comment`, `annotations` | See [Annotations](#annotations) | `// rdfs:label "Person"` | `sh:name`, `sh:description` |

A path is a predicate such as `ex:p`, or its inverse `^ex:p`. The values of an inverse path are the subjects of the triples that have the node as the object. It is `^ex:p` in ShEx and `sh:path [ sh:inversePath ex:p ]` in SHACL. All these triples must match the constraints, but `closed` and `EXTRA` only apply to the outgoing triples.

A path can also be a [property path](#property-paths), such as `ex:p/ex:q`.

Each property has the key `card` and the keys of a constraint on its values. A shape can also have the keys of a constraint, which is about the node itself:

| Key | Value | ShEx | SHACL |
| --- | --- | --- | --- |
| `datatype` | A datatype | `xsd:string` | `sh:datatype` |
| `nodeKind` | `IRI`, `BNode`, `Literal`, `NonLiteral`, `BNodeOrLiteral`, `IRIOrLiteral` or `TripleTerm` | `IRI`, `BNODE`, `LITERAL`, `NONLITERAL`, `TRIPLE` | `sh:nodeKind` |
| `class` | A class | `EXTRA a { a [ ex:Person ] }` | `sh:class` |
| `shape` | The label of a shape, or a shape without a label | `@ex:Person`, `{ ex:p . }` | `sh:node` |
| `values` | A list of values | `[ ex:a "b"@en 1 ]` | `sh:in` |
| `iriStem` | The start of an IRI | `[ ex:a~ ]` | `sh:nodeKind sh:IRI` and `sh:pattern` |
| `literalStem` | The start of a literal | `[ "a"~ ]` | `sh:nodeKind sh:Literal` and `sh:pattern` |
| `languageStem` | A language and its variants | `[ @en~ ]` | `sh:languageIn` |
| `language` | Exactly one language | `[ @en ]` | [A node expression](#conversion-to-shacl) |
| `minLength`, `maxLength` | A number | `MINLENGTH 2`, `MAXLENGTH 5` | `sh:minLength`, `sh:maxLength` |
| `length` | A number | `LENGTH 5` | `sh:minLength` and `sh:maxLength` |
| `pattern` | A regular expression | `/^a/` | `sh:pattern` |
| `minInclusive`, `minExclusive`, `maxInclusive`, `maxExclusive` | A number, or any literal in SHACL | `MININCLUSIVE 1` | `sh:minInclusive` |
| `totalDigits`, `fractionDigits` | A number | `TOTALDIGITS 5` | None |
| `or` | A list of constraints | `OR` | `sh:or` |
| `and` | A list of constraints | `AND` | `sh:and` |
| `not` | A constraint | `NOT` | `sh:not` |
| `card` | `n`, `min..max` or `min..*` | `{n}`, `{min,max}`, `{min,*}` | `sh:minCount`, `sh:maxCount` |

The values must conform to all the constraints of a property. The value of `datatype`, `nodeKind`, `class`, `shape`, `pattern`, `not`, the stems and `language` can also be a list, and the values must conform to all its items. The default cardinality is `1`, as in ShEx. In SHACL, the default is `0..*`.

A constraint in `or`, `and` and `not` is a mapping with the same keys, except `card`:

```yaml
ex:Contact:
  nodeKind: IRI
  not: { shape: { properties: { ex:blocked: {} } } }
  properties:
    ex:email: { or: [{ nodeKind: IRI }, { datatype: xsd:string }], card: 0..* }
```

A value in `values` is one of these:

- An IRI, such as `ex:a` or `<http://example.org/a>`.
- A number or a boolean, such as `1`, `2.50`, `1E0` or `true`. Its datatype is the one that Turtle gives it.
- A string with a Turtle literal in double quotes, such as `'"b"'`, `'"b"@en'` or `'"3"^^xsd:byte'`.

A value set of ShEx with values and stems is an `or`, and an exclusion is a `not`. This is `[ ex:top ex:c~ - ex:c0 ]`:

```yaml
ex:Concept:
  properties:
    ex:broader: { or: [{ values: [ex:top] }, { iriStem: ex:c, not: { values: [ex:c0] } }] }
```

`[ @~ ]` is the datatype `rdf:langString`, and `[ . - @en~ ]` is `not: { languageStem: en }`. The exclusion `- "a"` in ShEx is about the text of any literal, so it is `not: { nodeKind: Literal, pattern: '^a$' }`.

A pattern is a string, or a mapping if it has flags. Use single quotes, so that YAML does not change the backslashes:

```yaml
ex:Employee:
  properties:
    ex:code: { pattern: { regex: '^ab-\d+$', flags: i } }
    ex:nick: { datatype: xsd:string, minLength: 2, maxLength: 5 }
    ex:age: { datatype: xsd:integer, minInclusive: 18, maxExclusive: 67 }
```

Values are RDF terms, so `1` and `01` are different.

### The order

The model keeps the order of the source for the properties, the values and the operands of `OR` and `AND`. The conversions write this order. It has no meaning, so two models with a different order are equal.

`properties` is before `expressions` in the YAML syntax. If the source has another order, the key `order` has the paths:

```yaml
ex:Person:
  properties:
    ex:name: { datatype: xsd:string }
  order: [ex:tag, ex:name]
  expressions:
    - eachOf: [{ ex:tag: { values: [ex:a] } }, { ex:tag: { values: [ex:b] } }]
```

The triples of a shapes graph have no order. If a shape has several paths, the conversion to SHACL gives a `sh:order` to each property shape. The conversion from SHACL sorts the property shapes by their `sh:order`. Without `sh:order`, it sorts them by their path, and the model has no order.

The order has two limits:

- A constraint has each key one time, so `@ex:A AND IRI AND @ex:B` is `shape: [ex:A, ex:B], nodeKind: IRI` in the YAML syntax.
- The nodes of a shapes graph do not say if a node constraint is before the properties. A conversion from SHACL puts it first.

## Annotations

A shape with a label, and a property, can have annotations. They do not change which nodes conform to a shape, and two shapes with different annotations are equal:

```yaml
ex:Person:
  label: Person
  properties:
    ex:name: { datatype: xsd:string, label: ['"Name"@en', '"Nombre"@es'], comment: Their full name }
    ex:age: { card: 0..1, annotations: { ex:unit: ex:years, ex:rank: 2 } }
```

`label` is `rdfs:label` and `comment` is `rdfs:comment`. Their values are texts, or literals in double quotes as in Turtle. The values in `annotations` are the same as in `values`.

SHACL only gets the labels and the comments, as `sh:name` and `sh:description`. It has one of each in each language, so the conversion takes the first one. The annotations of a group or of a nested shape are not supported.

## Extended shapes

`extends` has the meaning of `EXTENDS` in ShEx: each triple of a node matches the shape or one of the shapes that it extends, but not several. In SHACL, the constraints of `sh:node` are about all the triples. Both are the same if the shapes have no predicate in common. Otherwise, or if one of the shapes is closed, `CoShaMo::shacl_obstacles` reports it.

ShEx ignores the `EXTRA` of an extended shape, and the model has no key for `EXTRA`. So the conversion from ShEx returns an error for an extended shape with `EXTRA`.

## Conjunctive and additive constraints

CoShaMo has the two ways to combine the constraints on a predicate:

- `properties` and the items of `expressions` are conjunctive, as in SHACL. All the triples with a predicate must satisfy each of them.
- The inside of a triple expression is additive, as in ShEx. Each triple matches only one constraint.

For example, a product needs one string and one integer in the first shape. In the second shape, it needs one value that is both, which is impossible:

```yaml
ex:Additive:
  expressions:
    - { eachOf: [{ ex:code: { datatype: xsd:string } }, { ex:code: { datatype: xsd:integer } }] }
ex:Conjunctive:
  properties:
    ex:code: { datatype: [xsd:string, xsd:integer] }
```

A triple expression is a mapping with these keys:

| Key | Value | ShEx |
| --- | --- | --- |
| A path | A property, as in `properties` | `ex:p IRI`, `^ex:p IRI` |
| `eachOf` | A list of triple expressions | `ex:p IRI ; ex:p LITERAL` |
| `oneOf` | A list of triple expressions | `ex:p . \| ex:q .` |
| `card` | A cardinality | The cardinality of the group |

With several keys, the triples must match all of them. So `{ ex:p: {}, ex:q: {}, card: 0..* }` is `( ex:p . ; ex:q . )*`.

The model has no key for `EXTRA`. `EXTRA ex:p { ex:p IRI }` accepts the values that are not IRIs, so it is the additive expression `ex:p IRI ; ex:p NOT IRI *`:

```yaml
ex:Person:
  expressions:
    - { eachOf: [{ ex:p: { nodeKind: IRI } }, { ex:p: { not: { nodeKind: IRI }, card: 0..* } }] }
```

If the constraint has no maximum, the other values are `ex:p . *`, which has the same meaning. The conversion to ShEx finds these expressions and writes `EXTRA`.

`EXTRA ex:p` has no effect if the shape has no constraint on `ex:p`. A closed shape rejects these triples, and an open shape accepts them.

### The start shape

The optional key `start` is the `start` of a ShEx schema. A ShEx validator uses it if a shape map does not say which shape a node must have. It is the label of a shape, or a mapping with the keys of a shape without a label:

```yaml
prefixes: { ex: http://example.org/ }
start: ex:Person
shapes:
  ex:Person:
    properties: { ex:name: {} }
```

SHACL, DCTAP and rdf-config have no start shape. The conversions to them ignore a label. A start shape without a label is an obstacle, because its constraints are not in another shape.

### Triple expressions in SHACL

SHACL has no additive operator, but it can count values. The conversion has two steps:

1. It writes the expression as a list of alternatives, in `sh:or`. In an alternative, each constraint has its own range of triples, and the ranges do not depend on each other.
2. For each predicate of an alternative, it counts the values with `sh:qualifiedValueShape`. If a value can satisfy several constraints, it counts sets of constraints. By the marriage theorem of Hall, these counts hold if and only if each value can match one constraint.

A test compares the result with the definition of ShEx for random expressions.

This is related to the Restricted ShEx of [Labra Gayo et al.](https://arxiv.org/abs/2604.20946), which has an equivalent fragment of SHACL. In both, a group with `;` cannot have `*`. The conversion also accepts groups with a maximum, such as `( ex:p . ; ex:q . ){2,3}`, because it can write all the repetitions.

Call `CoShaMo::shacl_obstacles` to know if a model has a conversion before you convert it. `coshamo2shacl` calls it first, and returns its result in `CoShaMoError::NotInShacl`:

```rust
use coshamo::CoShaMo;

let coshamo = CoShaMo::from_yaml(r#"
prefixes:
  ex: http://example.org/
shapes:
  ex:Calendar:
    expressions:
      - { ex:start: {}, ex:end: {}, card: 0..* }
"#)?;
let obstacles = coshamo.shacl_obstacles();
assert!(obstacles[0].reason.contains("depend on each other"));
# Ok::<(), coshamo::CoShaMoError>(())
```

These are the possible obstacles:

- The numbers of values depend on each other, as in `( ex:p . ; ex:q . )*`, or must be a multiple of another number, as in `( ex:p . {2} )*`.
- The result has too many combinations. This is a limit of the crate, not of SHACL.
- A shape refers to itself in a negation, or in a count with a maximum. The `shacl` crate rejects such a shapes graph.
- The facets `TOTALDIGITS` and `FRACTIONDIGITS`.
- `EXTENDS` between shapes with the same predicate or with a closed shape.
- A shape refers to itself through a [node expression](#conversion-to-shacl).
- A constraint on the triples of a property path.

The conversion from SHACL finds repeated predicates again if no value can satisfy two of the constraints. In other cases, such as `oneOf`, it gives another model with the same meaning. `sh:qualifiedValueShape` is always a triple expression: `EXTRA ex:p { ex:p IRI {1,2} }` has one or two IRIs and any other values. `sh:hasValue ex:a` is `EXTRA ex:p { ex:p [ ex:a ] }`. If the property has no place for other values, for example with `sh:maxCount 1`, both are a constraint on all the values.

## RDF 1.2

The model has the features of the [RDF 1.2 extension of ShEx](https://rudof-project.github.io/rudof/guides/shex-rdf12.html). A *triple term* is a triple in the position of an object. A *reifier* is a node that describes a triple. A triple is *non-asserted* if the graph has a reifier for it, but not the triple itself.

```rust
use coshamo::{CoShaMo, coshamo2shex};

let coshamo = CoShaMo::from_yaml(r#"
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    properties:
      ex:knows:
        shape: ex:Person
        card: 0..*
        reifiers: { shape: { properties: { ex:source: { nodeKind: IRI } } }, card: 1..* }
      nonAsserted ex:worksFor: { nodeKind: IRI, card: 0..1 }
  ex:Friendship:
    tripleTerm: { subject: { shape: ex:Person }, predicate: ex:knows, object: { shape: ex:Person } }
"#)?;
assert!(coshamo2shex(&coshamo).is_ok());
# Ok::<(), coshamo::CoShaMoError>(())
```

### Triple terms

The key `tripleTerm` is a constraint on the parts of a triple term. It can be in any constraint. Its value is a mapping with these keys, and all of them are optional:

| Key | Value | ShEx |
| --- | --- | --- |
| `subject`, `object` | A constraint | `S` and `O` in `<<( S P O )>>` |
| `predicate` | A predicate, a list of predicates or a constraint | `P` in `<<( S P O )>>` |
| `asserted` | `true` if the graph must have the triple, `false` if it cannot have it | `ASSERTED`, `NONASSERTED` |

Any triple term is `nodeKind: TripleTerm`. A value in `values` can also be a triple term, such as `'<<( ex:bob ex:knows ex:carol )>>'`.

### Reifiers

The key `reifiers` of a property describes the reifiers of each of its triples. It is a block or a list of blocks. A block has the keys of a constraint on the reifier, and `card`, the number of reifiers. The default is `1`.

| YAML | ShEx |
| --- | --- |
| `reifiers: { shape: ex:Source, card: 1..* }` | `{\| @ex:Source \|} +` |
| `reifiers: [{ shape: ex:Source }, { card: 0..* }]` | `{\| @ex:Source \|} {\| . \|} *` |

Each reifier matches one block, as in ShEx. Without `reifiers`, a triple can have any reifiers.

`reifiers` is a short form. The general key is `triple`. It is a constraint on the triple term of each triple of the property. The reifiers of a triple term are the values of its inverse path `^rdf:reifies`, so the first block of the table is the same as:

```yaml
ex:knows: { triple: { shape: { properties: { ^rdf:reifies: { shape: ex:Source, card: 1..* } } } } }
```

Thus the model does not need a special operator for reifiers. `Property::reifiers` returns the blocks if the constraint has this form. ShEx has no other constraints on a triple, and `CoShaMo::shex_obstacles` reports them.

### Non-asserted triples

A path can be about the non-asserted triples. It can be in `properties`, `expressions` and `order`:

| Path | Triples | ShEx |
| --- | --- | --- |
| `nonAsserted ex:p` | The ones with the predicate `ex:p` | `NONASSERTED ex:p` |
| `nonAsserted ^ex:p` | The ones that have the node as the object | `NONASSERTED ^ex:p` |
| `nonAsserted !(ex:p\|ex:q)` | The ones with any other predicate | `NONASSERTED .` |

In ShEx, the predicates that `NONASSERTED .` excludes are the ones that the shape mentions. In the model, the path has them, so it has the same meaning in any shape.

`closed` has two more values. With `nonAsserted`, a node can only have the non-asserted triples of the shape. With `all`, this also applies to the other triples. They are `CLOSED NONASSERTED` and `CLOSED ALL` in ShEx.

### Base directions

The key `direction` is `ltr` or `rtl`. `[ @ar--rtl ]` is `language: ar, direction: rtl`. A literal can have a direction, such as `'"مرحبا"@ar--rtl'`.

### Conversions

The conversions between ShEx, CoShaMo and UML keep all these features. DCTAP and rdf-config have none of them.

In ShEx, `NONASSERTED .` does not support `EXTRA NONASSERTED`. The model has no value for the triples that are extra for one predicate.

### Conversion to SHACL

The conversion uses SHACL Core if it can. For the other features, it uses the node expressions of SHACL 1.2:

| Constraint | SHACL |
| --- | --- |
| Any triple term | `sh:nodeKind sh:TripleTerm` |
| A triple term in `values` | `sh:in` |
| One block of `reifiers` with the cardinality `0..*` | `sh:reifierShape` |
| One block of `reifiers` with the cardinality `1..*` | `sh:reifierShape` and `sh:reificationRequired true` |
| Other `reifiers` | `shnex:matchAll` on the triple terms of the node |
| The parts of a triple term | `sparql:subject`, `sparql:predicate` and `sparql:object` |
| `asserted`, for a known predicate | `shnex:pathValues` from the subject |
| `asserted`, for any predicate | `sh:sparql` |
| A `nonAsserted` path | `shnex:nodesMatching`, and `shnex:count` for the cardinality |
| `language` | `sparql:lang` |
| `direction` | `sparql:langdir` |

SHACL validators do not support recursion through a node expression. Thus, a shape can refer to itself in the value of an asserted triple or in `sh:reifierShape`, but not in the other constraints of this table.

`shnex:nodesMatching` tests all the nodes of the data for each focus node. This can be slow with large data.

The conversion from SHACL reads `sh:reifierShape` and `sh:reificationRequired`. It does not read node expressions, so it returns an error for them.

## Features without a ShEx equivalent

The model has some features of SHACL that ShEx and DCTAP do not have. Call `CoShaMo::shex_obstacles` to find them in a model. `coshamo2shex` calls it first, and returns its result in `CoShaMoError::NotInShEx`. UML diagrams, HTML pages and comparisons show these features. SPARQL queries have the property paths.

```rust
use coshamo::{CoShaMo, coshamo2shacl};

let coshamo = CoShaMo::from_yaml(r#"
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Event:
    properties:
      ex:title: { uniqueLang: true, card: 1..* }
      ex:start: { datatype: xsd:date, lessThan: ex:end }
      ex:venue/ex:country: { nodeKind: IRI }
"#)?;
assert!(coshamo2shacl(&coshamo).is_ok());
let obstacles = coshamo.shex_obstacles();
assert_eq!(obstacles.len(), 3);
assert!(obstacles[0].reason.contains("lessThan"));
# Ok::<(), coshamo::CoShaMoError>(())
```

### Property paths

A property path has the syntax of SPARQL:

| Path | Values | SHACL |
| --- | --- | --- |
| `ex:p/ex:q` | The values of `ex:q` in the values of `ex:p` | `( ex:p ex:q )` |
| `ex:p\|ex:q` | The values of `ex:p` and of `ex:q` | `[ sh:alternativePath ( ex:p ex:q ) ]` |
| `^ex:p` | The nodes whose `ex:p` is this node | `[ sh:inversePath ex:p ]` |
| `ex:p*` | This node, its values of `ex:p`, the values of `ex:p` in them, and so on | `[ sh:zeroOrMorePath ex:p ]` |
| `ex:p+` | The same, without the first step | `[ sh:oneOrMorePath ex:p ]` |
| `ex:p?` | This node, and its values of `ex:p` | `[ sh:zeroOrOnePath ex:p ]` |

Use parentheses for groups, such as `(ex:p|ex:q)*`. In YAML, a path with `|` needs quotes. The values are a set, so `card` counts each value once, even if there are several ways to it.

`closed` does not allow the predicates of a property path, as in SHACL. Add them to `properties`, for example as `ex:p: { card: 0..* }`.

The model writes a path in its simplest form. For example, `^(ex:p/ex:q)` is `^ex:q/^ex:p`. Two paths with the same alternatives in a different order are equal.

### Constraints on all the values

These keys of a property are about all its values together:

| Key | Value | Meaning | SHACL |
| --- | --- | --- | --- |
| `uniqueLang` | `true` or `false` | Two values cannot have the same language tag | `sh:uniqueLang` |
| `equals` | A predicate or a list | The values are the same as the values of the predicate | `sh:equals` |
| `disjoint` | A predicate or a list | No value is also a value of the predicate | `sh:disjoint` |
| `subsetOf` | A path or a list | All the values are also values of the path | `sh:subsetOf` |
| `lessThan` | A predicate or a list | Each value is less than each value of the predicate | `sh:lessThan` |
| `lessThanOrEquals` | A predicate or a list | Each value is less than or equal to each value of the predicate | `sh:lessThanOrEquals` |

They can only be in `properties`, not in `expressions`, because a triple expression counts a part of the values. In SHACL, `sh:equals` and `sh:disjoint` can also be about the node itself. The model does not have this case.

## DCTAP

A DCTAP profile is a table. Each row is a property of a shape, and the columns are these parts of the model:

| Column | CoShaMo |
| --- | --- |
| `shapeID`, `shapeLabel` | The label of the shape, and its `label` annotation |
| `extendsID` | `extends`. This column is an extension of rudof |
| `propertyID`, `propertyLabel`, `note` | The path, and the annotations `label` and `comment` |
| `mandatory`, `repeatable` | `card`: `0..1`, `1`, `0..*` or `1..*`. An empty cell is `FALSE`. Without the column, the property is mandatory and not repeatable |
| `valueNodeType` | `nodeKind` |
| `valueDataType` | `datatype`. Several datatypes are an `or` |
| `valueShape` | `shape`. Several shapes are an `or` |
| `valueConstraint` with the type `picklist`, or without a type | `values` |
| `valueConstraint` with the type `IRIstem` or `languageTag` | `iriStem` or `languageStem`. Several values are an `or` |
| `valueConstraint` with the type `pattern`, `minLength`, `maxLength`, `minInclusive`, `minExclusive`, `maxInclusive` or `maxExclusive` | The facet with the same name |

Two rows of a shape with the same property are additive, as in ShEx.

The values of a picklist are IRIs or literals:

- If `valueNodeType` has only `IRI` or `bnode`, they are IRIs.
- If `valueNodeType` is `literal`, or if there is only a `valueDataType`, they are literals. Their datatype is `valueDataType` or `xsd:string`.
- In other cases, a value such as `ex:a` or `<http://example.org/a>` is an IRI. A value such as `red` or `12:30` is a string.

A profile has no prefix declarations. `Dctap2CoShaMo::with_prefixmap` and `Dctap2CoShaMo::with_base` give the prefixes and the start of the names without a prefix. `coshamo2dctap` writes names with the prefixes of the model, or full IRIs such as `<http://example.org/a>`.

DCTAP has fewer features than the other languages. `CoShaMo::dctap_obstacles` returns what a profile cannot have:

- Other cardinalities, inverse paths, property paths, `closed`, and constraints on the node itself.
- `uniqueLang`, `equals` and the other constraints on all the values.
- `class`, `not`, `and`, and `or` between different kinds of constraints.
- More than one facet, value set or stem in a property.
- Facets with flags, digits, and bounds that are not numbers.
- Values with a language, value sets with IRIs and literals, and values that contain `|`.
- Shapes inside other shapes, and shapes without an IRI.
- `oneOf`, and groups with a cardinality.

A profile has no target classes and no other annotations. The conversion does not report them, because they do not change which nodes conform to a shape.

```rust
# #[cfg(feature = "dctap")] {
use coshamo::{CoShaMo, coshamo2dctap};
use dctap::TapConfig;

let coshamo = CoShaMo::from_yaml(r#"
prefixes:
  ex: http://example.org/
shapes:
  ex:Person:
    properties:
      ex:knows: { shape: ex:Person, card: 0..* }
"#).unwrap();
let mut csv = Vec::new();
coshamo2dctap(&coshamo).unwrap().write_csv(&mut csv, &TapConfig::default()).unwrap();
assert!(String::from_utf8(csv).unwrap().contains("ex:Person,,ex:knows,,FALSE,TRUE,,,,,ex:Person,"));
# }
```

## rdf-config

[rdf-config](https://github.com/dbcls/rdf-config/blob/master/doc/spec.md) describes an RDF dataset with example values. The conversion reads the files `model.yaml` and `prefix.yaml`:

| rdf-config | CoShaMo |
| --- | --- |
| A subject, such as `Entry ex:1` | A shape. `RdfConfig2CoShaMo::with_base` gives the start of its label |
| `[]` in a subject | `nodeKind: BNode` |
| `a: ex:Entry` | `values` of `rdf:type`. Several classes have the cardinality `1..n` |
| A predicate with `?`, `*`, `+`, `{n}` or `{n,m}` | A property with `card` |
| An IRI, such as `<http://example.org/a>` or `ex:a` | `nodeKind: IRI` |
| The name of a subject | `shape` |
| `text`, `42`, `1.5`, `true`, `2020-05-21` | `datatype`: `xsd:string`, `xsd:integer`, `xsd:float`, `xsd:boolean`, `xsd:date` |
| `'"hoge"@en'`, `'"1.5"^^xsd:decimal'` | `datatype`: `rdf:langString`, `xsd:decimal` |
| `[]` in an object | `nodeKind: BNode`, and a `shape` with its predicates |
| An object without an example | Any value |
| The name of an object | The annotation `label` of the property |
| The example values | Annotations with the predicate `skos:example` |

A string is an IRI only if its prefix is in `prefix.yaml`. The conversion also has these rules:

- The objects of a predicate are alternatives, so `ex:p*` with the objects `A` and `B` is `or`. Without a suffix, each object can have one value, and the cardinality is `1..n`.
- A class becomes the `targetClass` of a shape if no other subject has it.
- If a predicate appears several times in a subject, each one has its own triples, as in ShEx.

The ShEx schemas of the rdf-config tools are different in some cases. For example, they do not have the content of blank nodes, and `'"hoge"@en'` is `xsd:string`.

`coshamo2rdf_config` needs names and examples. It takes them from the annotations. If there are none, the names come from the IRIs, and the examples are standard values such as `text`.

```rust
# #[cfg(feature = "rdf-config")] {
use coshamo::{CoShaMo, coshamo2rdf_config};

let coshamo = CoShaMo::from_yaml(r#"
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    targetClass: ex:Person
    properties:
      ex:birthDate: { datatype: xsd:date, card: 0..1 }
      ex:knows: { shape: ex:Person, card: 0..* }
"#).unwrap();
let config = coshamo2rdf_config(&coshamo).unwrap();
assert_eq!(config.model().unwrap().to_string(), "\
- Person:
    - a: ex:Person
    - ex:birthDate?:
        - birth_date: 2020-01-01
    - ex:knows*:
        - knows: Person
");
# }
```

An example value is not a constraint, so rdf-config has fewer features than the other languages. `CoShaMo::rdf_config_obstacles` returns what a document cannot have:

- `values`, except the classes of `rdf:type`.
- `class`, facets, stems, languages, `not` and `and`.
- `nodeKind`, except `IRI` and `BNode`. In a shape, only `BNode`.
- `closed`, `extends`, inverse paths and property paths.
- `uniqueLang`, `equals` and the other constraints on all the values.
- Shapes inside other shapes, except in blank nodes.
- `oneOf`, and groups with a cardinality.

## The simplest form

The conversions write each constraint in its simplest form, so that a ShEx schema and a SHACL shapes graph with the same meaning give the same model more often:

- A triple expression without repeated predicates or groups becomes `properties`, because its constraints do not share triples. `( ex:p . | ex:q . )*` becomes `ex:p . * ; ex:q . *`.
- `{ ex:p . } AND { ex:q . }` is one shape with two properties, because open shapes can be merged. Closed shapes are not merged.
- Double negations disappear, and nested `AND` and `OR` are flat.
- `LENGTH 5` is a minimum and a maximum length. Of two lengths or two numeric bounds of the same kind, only the strictest one stays.
- The bounds of the facets do not keep the datatype of a number, so `5`, `5.0` and `5E0` are the same bound.
- `sh:nodeKind sh:IRI` with a `sh:pattern` such as `"^http://example\\.org/a"` is an `iriStem`. The dot needs the backslash.
- `sh:xone` is a disjunction. Each alternative is one of the shapes and the negation of the others. The result has every shape several times, so avoid it for long lists.
- A blank node with a SHACL shape has no label in the model if only one shape refers to it. It keeps its label if it is recursive or has targets.
- A SHACL property shape is a shape with one property if no other shape refers to it, or if it has targets.
- A shape with `sh:deactivated true` has no constraints, because it accepts every node. In a closed shape, the predicate of a deactivated property shape is a property with any values.

## Unsupported features

The model does not cover all of ShEx and SHACL yet. By default, a conversion returns `CoShaMoError::NotImplemented` for a feature that it cannot represent.

`ConversionOptions::with_lossy` skips the features that do not hide a property or its value constraint, such as `CLOSED` or semantic actions. [`shapes_comparator`](https://crates.io/crates/shapes_comparator) uses this option.

`ConversionOptions::with_conformance_only` skips only the features that do not change which nodes conform to a shape, such as targets and messages. [`shapes_converter`](https://crates.io/crates/shapes_converter) uses this option.

`ConversionOptions::with_outline` also skips the value constraints that the model cannot represent, such as `EXTERNAL`. Use it for a diagram or a query, not for validation.

A ShEx reference such as `&:e` becomes a copy of the triple expression with that label.

`sh:deactivated` with a SHACL 1.2 node expression is an error, because its value can depend on the data.

The model does not have these features of [SHACL 1.2 Core](https://www.w3.org/TR/shacl12-core/), so the conversion reports them as unsupported:

- `sh:condition`
- `sh:closed sh:ByTypes`
- The new constraints about lists, and `sh:rootClass`, `sh:someValue`, `sh:singleLine` and `sh:uniqueValuesFor`
- Paths in `sh:equals`, `sh:disjoint`, `sh:lessThan` and `sh:lessThanOrEquals`
- Annotations of one constraint, such as `sh:minCount 1 {| sh:deactivated true |}`

`sh:class` also accepts the instances of the subclasses of a class. The ShEx constraint accepts only its direct instances, because ShEx does not use `rdfs:subClassOf`.

In CoShaMo and in SHACL, no blank node satisfies a length or a pattern. In ShEx, these facets apply to the label of a blank node, which has no meaning in RDF. The conversion to ShEx adds `NOT BNODE` where it is necessary. The conversion from ShEx returns an error for `BNODE` with these facets. For other constraints, such as `NONLITERAL LENGTH 5`, the result rejects the blank nodes.

SHACL has no `TOTALDIGITS` and `FRACTIONDIGITS`, and ShEx has no bounds that are not numbers, such as dates. The conversions to these languages return an error for them.

These features are not supported yet:

- `sh:equals` and `sh:disjoint` about the node itself.
- Other targets, imports, `ABSTRACT`, messages and semantic actions.

## Tests

[`tests/suite`](https://github.com/rudof-project/rudof/tree/master/coshamo/tests/suite) has a manifest and a set of tests. If DCTAP or rdf-config can represent the model of a test, the test also converts it to that language and back. Each test has a ShEx schema, a CoShaMo model and a SHACL shapes graph with the same semantics. If SHACL cannot represent the schema, the test has a part of the reason instead of a shapes graph.

## Documentation

See the [API reference](https://docs.rs/coshamo) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.

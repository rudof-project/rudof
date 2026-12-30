# rudof compare

`rudof compare` compares two shapes, or two RDF graphs:

- To compare shapes, give the schemas with `--schema1` and `--schema2`.
- To compare [RDF graphs](#comparing-rdf-data), give the graphs with `--data1` and `--data2`.

## Comparing shapes

This command compares the shape `http://example.org/Person` in the schemas `examples/shex/compare1.shex` and `examples/shex/compare2.shex`:

```sh
$ rudof compare --schema1 examples/shex/compare1.shex --format1 shexc --mode1 shex --schema2 examples/shex/compare2.shex --format2 shexc --mode2 shex --shape1 "http://example.org/Person" --shape2 "http://example.org/Person"
Shapes Comparison:
 Equal properties:
  - http://example.org/knows:
  - descr1:   - value: http://example.org/knows
  - datatype: @http://example.org/Person
  - cardinality: 0..*

  - descr2:   - value: http://example.org/knows
  - datatype: @http://example.org/Person
  - cardinality: 0..*


  - http://example.org/name:
  - descr1:   - value: http://example.org/name
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1

  - descr2:   - value: http://example.org/name
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1


 Properties in shape 1 that are not in shape 2:
  - http://example.org/worksFor:
  - descr:   - value: http://example.org/worksFor
  - datatype: @http://example.org/Organization
  - cardinality: 0..1


  - http://example.org/age:
  - descr:   - value: http://example.org/age
  - datatype: http://www.w3.org/2001/XMLSchema#integer
  - cardinality: 1


 Properties in shape 2 that are not in shape 1:
  - http://example.org/birthDate:
  - descr:   - value: http://example.org/birthDate
  - datatype: http://www.w3.org/2001/XMLSchema#date
  - cardinality: 0..1


  - http://example.org/email:
  - descr:   - value: http://example.org/email
  - datatype: nodekind(IRI)
  - cardinality: 1
```

Use `-r json` to get the result as JSON:

```sh
$ rudof compare --schema1 examples/shex/compare1.shex --format1 shexc --mode1 shex --schema2 examples/shex/compare2.shex --format2 shexc --mode2 shex --shape1 "http://example.org/Person" --shape2 "http://example.org/Person" -r json
{
  "equal_properties": {
    "http://example.org/name": {
      "description1": {
        "iri_ref": "http://example.org/name",
        "value_constraint": {
          "Datatype": "http://www.w3.org/2001/XMLSchema#string"
        },
        "cardinality": {
          "min": 1,
          "max": 1
        }
      },
      "description2": {
        "iri_ref": "http://example.org/name",
        "value_constraint": {
          "Datatype": "http://www.w3.org/2001/XMLSchema#string"
        },
        "cardinality": {
          "min": 1,
          "max": 1
        }
      }
    },
    "http://example.org/knows": {
      "description1": {
        "iri_ref": "http://example.org/knows",
        "value_constraint": {
          "Ref": "http://example.org/Person"
        },
        "cardinality": {
          "min": 0,
          "max": null
        }
      },
      "description2": {
        "iri_ref": "http://example.org/knows",
        "value_constraint": {
          "Ref": "http://example.org/Person"
        },
        "cardinality": {
          "min": 0,
          "max": null
        }
      }
    }
  },
  "properties1": {
    "http://example.org/age": {
      "description": {
        "iri_ref": "http://example.org/age",
        "value_constraint": {
          "Datatype": "http://www.w3.org/2001/XMLSchema#integer"
        },
        "cardinality": {
          "min": 1,
          "max": 1
        }
      }
    },
    "http://example.org/worksFor": {
      "description": {
        "iri_ref": "http://example.org/worksFor",
        "value_constraint": {
          "Ref": "http://example.org/Organization"
        },
        "cardinality": {
          "min": 0,
          "max": 1
        }
      }
    }
  },
  "properties2": {
    "http://example.org/email": {
      "description": {
        "iri_ref": "http://example.org/email",
        "value_constraint": {
          "NodeKind": "IRI"
        },
        "cardinality": {
          "min": 1,
          "max": 1
        }
      }
    },
    "http://example.org/birthDate": {
      "description": {
        "iri_ref": "http://example.org/birthDate",
        "value_constraint": {
          "Datatype": "http://www.w3.org/2001/XMLSchema#date"
        },
        "cardinality": {
          "min": 0,
          "max": 1
        }
      }
    }
  }
}
```

### Compare ShEx with SHACL

`rudof` can compare a ShEx shape with a SHACL shape. A SHACL property shape is a shape with one property. Use `--mode1` and `--mode2` to select the language of each schema. SHACL needs an RDF format, for example `--format2 turtle`.

`rudof` converts both shapes to [CoShaMo](https://crates.io/crates/coshamo), the Common Shapes Model. The comparison pairs the properties by path. A predicate and its inverse, such as `^:p`, are different. A property that both shapes have is in `Equal properties` if it has the same cardinality and the same value constraint in both. If not, it is in [`Properties with different cardinalities`](#cardinalities), in [`Properties with different value constraints`](#value-constraints), or in both lists. The comparison ignores targets and closed shapes. It also ignores the constraints on the node itself, such as a node kind.

`rudof` returns an error if it cannot represent a property of the shape. It also returns an error if a logical operator or a reference hides some properties, as in `{ :p . } OR { :q . }` or `{ :p . } AND @:Other`.

Several triple constraints on the same predicate, constraints with `EXTRA`, choices with `|` and groups are triple expressions. They are different from several property shapes with the same path, because each triple matches only one constraint. The comparison lists the triple expressions apart. Two of them are equal only if all their constraints and cardinalities are equal. For example, a SHACL shape has the triple expression of `{ :code xsd:string ; :code xsd:integer }` if it counts each kind of value with `sh:qualifiedValueShape`:

```sh
$ rudof compare --schema1 product.shex --schema2 product.ttl --mode2 shacl --format2 turtle --shape1 http://example.org/Product --shape2 http://example.org/Product
Shapes Comparison:
 Equal triple expressions:
  - (http://example.org/code http://www.w3.org/2001/XMLSchema#integer 1 ; http://example.org/code http://www.w3.org/2001/XMLSchema#string 1) 1
```

In this example, `product.ttl` is the [conversion of `product.shex` to SHACL](convert.md#repeated-predicates-choices-groups-and-extra).

This command compares `examples/shex/compare2.shex` with its SHACL version, `examples/shacl/compare2.ttl`:

```sh
$ rudof compare --schema1 examples/shex/compare2.shex --schema2 examples/shacl/compare2.ttl --mode2 shacl --format2 turtle --shape1 "http://example.org/Person" --shape2 "http://example.org/Person"
Shapes Comparison:
 Equal properties:
  - http://example.org/knows:
  - descr1:   - value: http://example.org/knows
  - datatype: @http://example.org/Person
  - cardinality: 0..*

  - descr2:   - value: http://example.org/knows
  - datatype: @http://example.org/Person
  - cardinality: 0..*


  - http://example.org/birthDate:
  - descr1:   - value: http://example.org/birthDate
  - datatype: http://www.w3.org/2001/XMLSchema#date
  - cardinality: 0..1

  - descr2:   - value: http://example.org/birthDate
  - datatype: http://www.w3.org/2001/XMLSchema#date
  - cardinality: 0..1


  - http://example.org/email:
  - descr1:   - value: http://example.org/email
  - datatype: nodekind(IRI)
  - cardinality: 1

  - descr2:   - value: http://example.org/email
  - datatype: nodekind(IRI)
  - cardinality: 1


  - http://example.org/name:
  - descr1:   - value: http://example.org/name
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1

  - descr2:   - value: http://example.org/name
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1
```

The order of the properties can change between runs.

### Cardinalities

The cardinality is the number of values that a property can have. `1` is exactly one value, `0..1` is an optional value, and `0..*` is any number of values. In JSON, `max` is `null` if there is no maximum.

The defaults of ShEx and SHACL are different. In ShEx, a property without a cardinality has exactly one value. In SHACL, a property without `sh:minCount` and `sh:maxCount` has any number of values. For example, this is `person.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person { :name xsd:string ; :phone xsd:string * }
```

This is `person.ttl`. The property `:name` has no `sh:maxCount`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ] ;
  sh:property [ sh:path :phone ; sh:datatype xsd:string ] .
```

```sh
$ rudof compare --schema1 person.shex --schema2 person.ttl --mode2 shacl --format2 turtle --shape1 http://example.org/Person --shape2 http://example.org/Person
Shapes Comparison:
 Equal properties:
  - http://example.org/phone:
  - descr1:   - value: http://example.org/phone
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 0..*

  - descr2:   - value: http://example.org/phone
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 0..*


 Properties with different cardinalities:
  - http://example.org/name:
  - descr1:   - value: http://example.org/name
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1

  - descr2:   - value: http://example.org/name
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1..*
```

### Value constraints

A value constraint says which values a property can have, for example a datatype, a node kind or a value set. The order of the operands of `AND` and `OR` has no meaning. For example, this is `book1.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Book { :title xsd:string ; :author IRI + }
```

In `book2.shex`, the authors are literals:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Book { :title xsd:string ; :author LITERAL + }
```

```sh
$ rudof compare --schema1 book1.shex --schema2 book2.shex --shape1 http://example.org/Book --shape2 http://example.org/Book
Shapes Comparison:
 Equal properties:
  - http://example.org/title:
  - descr1:   - value: http://example.org/title
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1

  - descr2:   - value: http://example.org/title
  - datatype: http://www.w3.org/2001/XMLSchema#string
  - cardinality: 1


 Properties with different value constraints:
  - http://example.org/author:
  - descr1:   - value: http://example.org/author
  - datatype: nodekind(IRI)
  - cardinality: 1..*

  - descr2:   - value: http://example.org/author
  - datatype: nodekind(Literal)
  - cardinality: 1..*
```

rudof compares the form of the constraints. It does not detect two different constraints that accept the same values. For example, a reference to a shape is different from the same shape nested in the property.

To ignore the value constraints, set `ignore_value_constraints` in the [`[comparator]`](../references/config.md#comparator--shape-comparison) table of the configuration file. For example, this is `comparator.toml`:

```toml
[comparator]
ignore_value_constraints = true
```

```sh
rudof compare --schema1 book1.shex --schema2 book2.shex --shape1 http://example.org/Book --shape2 http://example.org/Book -c comparator.toml
```

The result does not show the value constraints, and `:author` is in `Equal properties`.

### Reifiers

In RDF 1.2, a [reifier](../guides/rdf12.md#reifiers) describes a triple. The comparison includes the shapes of the reifiers. For example, this is `examples/rdf12/shex/works.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

# Each :worksFor triple has a start date, and it can have an end date
:Person {
  :name LITERAL ;
  :worksFor IRI * {| :start xsd:date ; :end xsd:date ? |}
}
```

In `examples/rdf12/convert/works_source.shex`, the reifiers have a source:

```shex
PREFIX : <http://example.org/>

# Each :worksFor triple has a source
:Person {
  :name LITERAL ;
  :worksFor IRI * {| :source IRI |}
}
```

```sh
$ rudof compare --schema1 examples/rdf12/shex/works.shex --schema2 examples/rdf12/convert/works_source.shex --shape1 http://example.org/Person --shape2 http://example.org/Person
Shapes Comparison:
 Equal properties:
  - http://example.org/name:
  - descr1:   - value: http://example.org/name
  - datatype: nodekind(Literal)
  - cardinality: 1

  - descr2:   - value: http://example.org/name
  - datatype: nodekind(Literal)
  - cardinality: 1


 Properties with different value constraints:
  - http://example.org/worksFor:
  - descr1:   - value: http://example.org/worksFor
  - datatype: nodekind(IRI)
  - cardinality: 0..*
  - triple: { ^http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies { http://example.org/start http://www.w3.org/2001/XMLSchema#date 1 ; http://example.org/end http://www.w3.org/2001/XMLSchema#date 0..1 } 1 }

  - descr2:   - value: http://example.org/worksFor
  - datatype: nodekind(IRI)
  - cardinality: 0..*
  - triple: { ^http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies { http://example.org/source nodekind(IRI) 1 } 1 }
```

The two shapes accept the same values for `:worksFor`, but they need different reifiers. Thus `:worksFor` is in `Properties with different value constraints`. The lines `triple` show the constraints on the reifiers.

### Python

In Python, the class [Rudof](https://pyrudof.readthedocs.io/en/latest/library.html#rudof) has the method [`compare_schemas_str`](https://pyrudof.readthedocs.io/en/latest/library.html#pyrudof.Rudof.compare_schemas_str).

## Comparing RDF data
With `--data1` and `--data2`, `compare` tells if two RDF graphs are equal, or if one contains the other. The labels of the blank nodes can be different. The graphs can have RDF 1.2 triple terms.

The result is one of:

| Result | Meaning |
|--------|---------|
| `isomorphic` | Both graphs are equal up to blank node renaming |
| `equivalent` | Each graph is contained in the other, but they are not isomorphic (only with `--subgraph-mode homomorphic` or `entailment`) |
| `subgraph` | The first graph is contained in the second, but not the other way round |
| `supergraph` | The second graph is contained in the first, but not the other way round |
| `different` | Neither graph is contained in the other |

### Subgraph modes

`--subgraph-mode` sets what the blank nodes of a graph can map to, when rudof tests whether the other graph contains it:

- `injective` (default): one-to-one onto blank nodes, so the first graph is isomorphic to a subgraph of the second.
- `homomorphic`: onto blank nodes, several possibly onto the same one.
- `entailment`: onto any term (IRI, literal, blank node or triple term), several possibly onto the same one. This is [simple entailment](https://www.w3.org/TR/rdf12-semantics/#simpleentailment): `subgraph` means the second graph entails the first.

For example, with `general.ttl`:

```turtle
prefix : <http://example.org/>
:alice :knows [ :name "Bob" ] .
```

and `specific.ttl`:

```turtle
prefix : <http://example.org/>
:alice :knows :bob .
:bob :name "Bob" .
```

```sh
$ rudof compare --data1 general.ttl --data2 specific.ttl
different: neither the first graph nor the second graph is contained in the other (mode: injective)
$ rudof compare --data1 general.ttl --data2 specific.ttl --subgraph-mode entailment
subgraph: the first graph is contained in the second graph, but not the other way round (mode: entailment)
```

A graph with redundant blank nodes (`:a :p [], [] .`) and its lean version (`:a :p [] .`) are `subgraph` with the default mode, and `equivalent` with the other two.

<div class="warning">These checks are NP-complete in general: the worst case is exponential in the number of blank nodes. Ground triples are checked directly and the search is pruned, so typical data is fast.</div>

### Showing the differences

`--show-diff` also lists the triples of each graph that are not in the other graph. It also shows how their blank nodes were matched. The triples use the prefixes of the documents: those of the first document, and those of the second document that the first one does not have. The `PREFIX` declarations come first. IRIs without a prefix are written in full. Blank nodes keep the labels of their documents. With `bob.ttl`:

```turtle
prefix : <http://example.org/>
:alice :knows _:b .
_:b :name "Bob" .
```

and `robert.ttl`:

```turtle
prefix : <http://example.org/>
:alice :knows _:c .
_:c :name "Robert" .
```

```sh
$ rudof compare --data1 bob.ttl --data2 robert.ttl --show-diff
different: neither the first graph nor the second graph is contained in the other (mode: injective)
PREFIX : <http://example.org/>
Only in the first graph (1):
  _:b :name "Bob" .
Only in the second graph (1):
  _:c :name "Robert" .
Blank nodes of the first graph matched in the second graph:
  _:b = _:c
```

With `-r json`, the output has these fields:

- `relation`, `mode` and `exact`.
- `only_in_first` and `only_in_second`: triples in N-Triples with full IRIs, without the final `.`.
- `first_to_second` and `second_to_first`: `[blank node, term]` pairs.

How the blank nodes are matched:

- When one graph is contained in the other, the mapping found by the containment check is used, and the diff is exact.
- Otherwise, rudof searches for the mapping that leaves the fewest unmatched triples. That problem is NP-hard, so rudof first pairs blank nodes with the same neighbourhood and matches the others greedily. If that result is not provably the best one, an exact search improves it, in at most `--exact-search-limit` steps (100000 by default). Past the limit the heuristic result is kept and rudof says the diff is approximate.

Both lists come from one mapping, from one graph into the other. With `--subgraph-mode homomorphic` or `entailment`, several blank nodes can map to the same term. So a diff can be empty for graphs that are not isomorphic. For example, `:a :p :a` contains `_:b :p _:b`, and the mapping `_:b = :a` matches every triple of both.

### Formats and base IRIs

rudof reads both graphs as Turtle, unless `--format1` or `--format2` gives another format (`turtle`, `ntriples`, `rdfxml`, `trig`, `n3`, `nquads` or `jsonld`). `--base1` and `--base2` set their base IRIs. `--shape1`, `--shape2`, `--mode1`, `--mode2` and `--target-folder` apply only to schemas.

For example, these commands write `alice.ttl` as N-Triples and compare the two files:

```turtle
prefix : <http://example.org/>
:alice :name "Alice" ; :knows _:b .
_:b :name "Bob" .
```

```sh
$ rudof data alice.ttl -r ntriples -o alice.nt
$ rudof compare --data1 alice.ttl --data2 alice.nt --format2 ntriples
isomorphic: the first graph and the second graph are equal up to blank node renaming (mode: injective)
```

### JSON output

`-r json` prints the result for programs:

```sh
$ rudof compare --data1 general.ttl --data2 specific.ttl --subgraph-mode entailment -r json
{
  "mode": "entailment",
  "relation": "subgraph"
}
```

### In the shell

In the [shell](./shell.md), `--data1` can be left out: the loaded data is then the first graph, compared with `--data2` (also with `--show-diff`):

```
rudof> data general.ttl
2 triple(s) loaded
rudof> compare --data2 specific.ttl --subgraph-mode entailment
subgraph: the loaded data is contained in the given graph, but not the other way round (mode: entailment)
```

## Options

```text
$ rudof compare --help
Compare two schemas or shapes (--schema1, --schema2), or two RDF graphs (--data1, --data2)

Usage: rudof compare [OPTIONS]

Options:
      --mode <MODE>
          What to compare: two schemas, or two RDF graphs [default: schema with --schema1 and --schema2, data with --data1 and --data2]

          Possible values:
          - schema: Two schemas (ShEx, SHACL, ...), shape by shape
          - data:   Two RDF graphs, up to blank node renaming

      --mode1 <MODE>
          Input mode first schema (schema mode)

          [default: shex]
          [possible values: shacl, shex, dctap, service]

      --mode2 <MODE>
          Input mode second schema (schema mode)

          [default: shex]
          [possible values: shacl, shex, dctap, service]

      --schema1 <INPUT>
          First schema (URI, file or - for stdin)

      --schema2 <INPUT>
          Second schema (URI, file or - for stdin)

      --data1 <INPUT>
          First RDF graph (URI, file or - for stdin). If omitted with --data2, the loaded data (in the shell)

      --data2 <INPUT>
          Second RDF graph (URI, file or - for stdin)

      --format1 <FORMAT>
          Format of the first input [default: shexc in schema mode, turtle in data mode]

          [possible values: shexc, shexj, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld]

      --format2 <FORMAT>
          Format of the second input [default: shexc in schema mode, turtle in data mode]

          [possible values: shexc, shexj, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld]

      --base1 <IRI>
          Base IRI of the first input

      --base2 <IRI>
          Base IRI of the second input

      --subgraph-mode <MODE>
          Data mode: how blank nodes may be mapped when checking containment: one-to-one onto blank nodes (injective), onto blank nodes (homomorphic), or onto any term, i.e. simple entailment (entailment)

          [default: injective]
          [possible values: injective, homomorphic, entailment]

      --show-diff
          Data mode: also show the triples of each graph that the other one does not have

      --exact-search-limit <STEPS>
          Data mode, with --show-diff: maximum steps of the search for the best blank node mapping; past it the diff is approximate [default: 100000]

  -r, --result-format <FORMAT>
          Result format

          [default: internal]
          [possible values: internal, json]

  -t, --target-folder <FOLDER>
          Target folder

      --shape1 <LABEL>
          shape1 (default = START, schema mode)

      --shape2 <LABEL>
          shape2 (default = START, schema mode)

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

      --show-time <SHOW_TIME>
          Show processing time

          [possible values: true, false]

  -c, --config-file <FILE>
          Config file name

  -o, --output-file <FILE>
          Output file name, default = terminal

      --force-overwrite
          Force overwrite to output file if it already exists

  -h, --help
          Print help (see a summary with '-h')
```

## See also

- [`rudof convert`](./convert.md): convert a schema to another language.
- [`rudof data`](./data.md): read, convert and merge RDF data.
- [Library: conversion and comparison](../library/rust/conversion.md): compare schemas from Rust.

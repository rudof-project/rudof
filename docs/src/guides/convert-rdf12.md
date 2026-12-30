# Convert schemas with RDF 1.2

`rudof convert` can convert the RDF 1.2 features of a schema. This page has one small example for each conversion. To learn the syntax of the schemas, read [ShEx for RDF 1.2](./shex-rdf12.md) and [SHACL for RDF 1.2](./shacl-rdf12.md) first.

| Feature | ShEx | CoShaMo | UML | SHACL |
| --- | --- | --- | --- | --- |
| Triple terms | Yes | Yes | Yes | To SHACL only |
| Reifiers | Yes | Yes | Yes | Yes, for one block with `*` or `+`. If not, to SHACL only |
| Non-asserted triples | Yes | Yes | Yes | To SHACL only |
| Base directions | Yes | Yes | Yes | To SHACL only |

"To SHACL only" means that rudof can write the feature in SHACL, but it cannot read it back. There are two exceptions. rudof reads `sh:nodeKind sh:TripleTerm` and the triple terms in `sh:hasValue` and `sh:in`.

DCTAP and rdf-config do not have these features. The conversion to them gives an error.

The files are in [`examples/rdf12`](https://github.com/rudof-project/rudof/tree/master/examples/rdf12).

## ShEx and CoShaMo

[CoShaMo](../cli_usage/convert.md#coshamo) is the model that rudof uses between the languages. You can write it in YAML. This is `examples/rdf12/convert/people.yaml`:

```yaml
prefixes:
  "": http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  :Person:
    properties:
      :name: { nodeKind: Literal }
      :says: { tripleTerm: { subject: { nodeKind: IRI }, predicate: :knows, object: { nodeKind: IRI } }, card: 0..* }
      :worksFor: { nodeKind: IRI, card: 0..*, reifiers: { shape: ":Job" } }
  :Job:
    properties:
      :start: { datatype: xsd:date }
```

- `tripleTerm` describes the parts of a triple term.
- `reifiers` gives the shape of the reifiers of each triple.

This command converts it to ShEx:

```sh
$ rudof convert -m coshamo -s examples/rdf12/convert/people.yaml -x shex
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name LITERAL; :says <<( IRI :knows IRI )>> *; :worksFor IRI * {| @:Job |} }
:Job { :start xsd:date }
```

The model can also have non-asserted triples. This command shows the model of `candidates.shex`:

```sh
$ rudof convert -m shex -s examples/rdf12/shex/candidates.shex -x coshamo
prefixes:
  "": http://example.org/
shapes:
  ":Candidate":
    properties:
      ":name": { nodeKind: Literal }
      nonAsserted :worksFor: { nodeKind: IRI, reifiers: { shape: { properties: { ":source": { nodeKind: IRI } } } } }
```

These are the keys for RDF 1.2:

| Key | Example | ShEx |
| --- | --- | --- |
| `tripleTerm` | `tripleTerm: { predicate: :knows }` | `<<( . :knows . )>>` |
| `asserted` | `tripleTerm: { predicate: :knows, asserted: true }` | `ASSERTED <<( . :knows . )>>` |
| `reifiers` | `reifiers: { shape: ":Job", card: 1..* }` | `{\| @:Job \|} +` |
| `nonAsserted` | `nonAsserted :worksFor: { nodeKind: IRI }` | `NONASSERTED :worksFor IRI` |
| `closed` | `closed: nonAsserted`, `closed: all` | `CLOSED NONASSERTED`, `CLOSED ALL` |
| `direction` | `{ language: ar, direction: rtl }` | `[ @ar--rtl ]` |

The [README of the `coshamo` crate](https://github.com/rudof-project/rudof/blob/master/coshamo/README.md#rdf-12) describes all of them.

## From ShEx to SHACL

### Reifiers

This is `examples/rdf12/convert/source.shex`. Each `:knows` triple has one or more reifiers, and each reifier has a source:

```shex
PREFIX : <http://example.org/>

:Person {
  :knows IRI * {| :source IRI |} +
}
```

The result has `sh:reifierShape` and `sh:reificationRequired`:

```sh
$ rudof convert -m shex -s examples/rdf12/convert/source.shex -x shacl -r turtle
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Person sh:property _:b0 ;
	a sh:NodeShape .
_:b1 sh:property _:b2 ;
	a sh:NodeShape .
_:b0 sh:reifierShape _:b1 ;
	a sh:PropertyShape ;
	sh:path :knows ;
	sh:reificationRequired true ;
	sh:nodeKind sh:IRI .
_:b2 sh:minCount 1 ;
	a sh:PropertyShape ;
	sh:path :source ;
	sh:maxCount 1 ;
	sh:nodeKind sh:IRI .
```

SHACL Core has these properties only for one block with `*` or `+`:

| ShEx | Meaning | SHACL |
| --- | --- | --- |
| `{\| :source IRI \|} *` | Any number of reifiers | `sh:reifierShape` |
| `{\| :source IRI \|} +` | One or more reifiers | `sh:reifierShape` and `sh:reificationRequired true` |
| `{\| :source IRI \|}` | Exactly one reifier | A node expression |

If the exact number of reifiers is not important, use `*` or `+`. The SHACL shapes are then shorter, and more validators support them.

### Other features

SHACL Core cannot represent the other features. The result has [node expressions](https://www.w3.org/TR/shacl12-node-expr/) of SHACL 1.2, in `sh:expression`. A constraint on a non-asserted triple with any predicate also has `sh:sparql`. The validator must support these parts of SHACL. `rudof shacl-validate` supports them.

The node expressions are long, but you do not need to read them. For example, `examples/rdf12/shex/works.shex` needs exactly one reifier for each triple:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

# Each :worksFor triple has a start date, and it can have an end date
:Person {
  :name LITERAL ;
  :worksFor IRI * {| :start xsd:date ; :end xsd:date ? |}
}
```

This command converts it to SHACL. The shape map gives the targets:

```sh
rudof convert -m shex -s examples/rdf12/shex/works.shex --shapemap examples/rdf12/shex/works.sm -x shacl -r turtle -o works_shacl.ttl
```

Validate the data with the result:

```sh
$ rudof shacl-validate --shapes works_shacl.ttl examples/rdf12/shex/works.ttl -r compact
╭──────────────┬────────┬──────────────────────────────────┬──────┬────────┬──────────────╮
│ Severity     │ Node   │ Component                        │ Path │ Value  │ Source shape │
├──────────────┼────────┼──────────────────────────────────┼──────┼────────┼──────────────┤
│ sh:Violation │ :carol │ sh:ExpressionConstraintComponent │      │ :carol │ :Person      │
├──────────────┼────────┼──────────────────────────────────┼──────┼────────┼──────────────┤
│ sh:Violation │ :bob   │ sh:ExpressionConstraintComponent │      │ :bob   │ :Person      │
╰──────────────┴────────┴──────────────────────────────────┴──────┴────────┴──────────────╯
```

Bob and Carol are not valid. The [validation with ShEx](./shex-rdf12.md#reifiers) has the same result.

## From SHACL to ShEx

rudof can convert `sh:reifierShape`, `sh:reificationRequired`, `sh:nodeKind sh:TripleTerm` and the triple terms in `sh:hasValue` and `sh:in`. For example, these are the shapes `examples/rdf12/shacl/works_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :name ;
  sh:property :worksForShape .

:worksForShape a sh:PropertyShape ;
  sh:path :worksFor ;
  sh:reifierShape :JobShape ;
  sh:reificationRequired true .

# The shape of each reifier
:JobShape a sh:NodeShape ;
  sh:property :startShape .

:startShape a sh:PropertyShape ;
  sh:path :start ;
  sh:datatype xsd:date ;
  sh:minCount 1 .
```

```sh
$ rudof convert -m shacl -s examples/rdf12/shacl/works_shapes.ttl -x shex
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix : <http://example.org/>
:JobShape { :start xsd:date + }
:PersonShape { :worksFor . * {| @:JobShape |} + }
```

`:start` has the cardinality `+`, because the SHACL shape has no `sh:maxCount`.

These are other examples:

```sh
$ rudof convert -m shacl -s examples/rdf12/shacl/says_shapes.ttl -x shex
prefix sh: <http://www.w3.org/ns/shacl#>
prefix : <http://example.org/>
:PersonShape { :says TRIPLE * }
```

```sh
$ rudof convert -m shacl -s examples/rdf12/shacl/says_carol_shapes.ttl -x shex
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
:WitnessShape EXTRA :says { :says  [ <<( :bob :knows :carol )>> ] }
```

rudof cannot convert a node expression to ShEx. It gives an error:

```sh
$ rudof convert -m shacl -s examples/rdf12/shacl/says_knows_shapes.ttl -x shex
Error: Conversion error: Conversion error from 'shacl' to 'shex' with input format 'turtle' and output format 'default': Not implemented feature: sh:expression in a property shape
```

## UML

### From ShEx to UML

This is `examples/rdf12/convert/knows.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
  :name LITERAL ;
  :knows @:Person * {| :source IRI |} ;
  :worksFor @:Company * {| @:Job |} ;
  NONASSERTED :worksFor @:Company *
}

:Company { :name LITERAL }

:Job { :start xsd:date }

:Friendship <<( @:Person :knows @:Person )>>
```

This command draws the diagram:

```sh
rudof convert -m shex -s examples/rdf12/convert/knows.shex -x uml -r svg --viz-engine graphviz -o knows.svg
```

![The diagram of the schema](../assets/img/uml_rdf12.svg)

- An arrow with reifiers goes through a node `{| |}`, which is the triple. A dashed line joins this node to the box of each reifier. It is similar to an association class in UML.
- The arrow of a non-asserted triple is dashed, and has the word `NONASSERTED`.
- The lines `subject` and `object` join a triple term to its shapes.
- Small reifiers of a property that is not an arrow are text in the box. For example, `:age xsd:integer {| :source IRI |}` is one line.

[From ShEx to UML](../cli_usage/convert.md#from-shex-to-uml) describes all the parts of a diagram.

### From UML to ShEx

You can also write a diagram by hand in PlantUML. This is `examples/rdf12/convert/works.puml`:

```text
@startuml
' prefix : <http://example.org/>
' prefix xsd: <http://www.w3.org/2001/XMLSchema#>
class ":Person" as person {
:name LITERAL
}
class ":Company" as company {
:name LITERAL
}
class ":Job" as job {
:start xsd:date
}
usecase "{| |}" as reifiers

person -- reifiers : :worksFor
reifiers --> "*" company
reifiers -- job
@enduml
```

The arrow of `:worksFor` has two parts. The first part goes from `person` to the node `{| |}`. The second part goes from this node to `company`, and it has the cardinality. The line to `job` gives the shape of the reifiers.

```sh
$ rudof convert -m uml -s examples/rdf12/convert/works.puml -x shex
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name LITERAL; :worksFor @:Company * {| @:Job |} }
:Company { :name LITERAL }
:Job { :start xsd:date }
```

## Compare schemas

[`rudof compare`](../cli_usage/compare.md#reifiers) also compares the reifiers of each property.

## Limits

- In a conversion to SHACL, a shape cannot refer to itself through a node expression. For example, `:S { :says <<( . :p @:S )>> }` gives an error.
- The conversions do not support `EXTRA NONASSERTED` in a shape with `NONASSERTED .`.
- The SHACL shapes for `NONASSERTED` test all the nodes of the data for each focus node. This can be slow with large data.
- The conversion to SPARQL gives an error for `NONASSERTED`. It ignores the reifiers.

## See also

- [rudof convert](../cli_usage/convert.md)
- [ShEx for RDF 1.2](./shex-rdf12.md)
- [SHACL for RDF 1.2](./shacl-rdf12.md)

# ShEx for RDF 1.2

RDF 1.2 adds three features to RDF:

- A *triple term*, such as `<<( :alice :knows :bob )>>`, is a triple in the position of an object.
- A *reifier* is a node that describes a triple. It has the property `rdf:reifies`, and its value is a triple term.
- A string with a language tag can have a *base direction*, such as `"مرحبا"@ar--rtl`.

`rudof` has an extension of ShEx for these features. This extension is a proposal. It is not part of the ShEx specification, and it can change.

## An example

This is the schema `examples/rdf12/shex/friends.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

# Each :knows triple has one reifier with its source and its date
:Person {
  :name LITERAL ;
  :knows @:Person * {| :source IRI ; :since xsd:date ? |}
}

# The graph has a statement about :worksFor, but not the triple itself
:Candidate {
  NONASSERTED :worksFor IRI {| :source IRI |}
}

# A triple term that says who knows whom
:Friendship <<( @:Person :knows @:Person )>>
```

This is the data `examples/rdf12/shex/friends.ttl`. Dave has a statement with a source, but the graph does not contain the triple of the statement:

```turtle
PREFIX : <http://example.org/>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:alice :name "Alice" ;
  :knows :bob {| :source :web ; :since "2020-01-01"^^xsd:date |} .

:bob :name "Bob" .

:carol :name "Carol" ;
  :knows :bob .

<< :dave :worksFor :acme >> :source :web .
```

The shape map `examples/rdf12/shex/friends.sm` selects the nodes. Its last line selects all the triple terms with a reifier:

```text
:alice@:Person,
:bob@:Person,
:carol@:Person,
:dave@:Candidate,
{ _ rdf:reifies FOCUS }@:Friendship
```

Validate the data:

```sh
$ rudof shex-validate -s examples/rdf12/shex/friends.shex -m examples/rdf12/shex/friends.sm examples/rdf12/shex/friends.ttl

╭───────────────────────────────┬─────────────┬────────┬───────────────────────╮
│ Node                          │ Shape       │ Status │ Summary               │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ <<( :alice :knows :bob )>>    │ :Friendship │ OK     │ Triple term <<( :ali… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ :alice                        │ :Person     │ OK     │ Shape passed :alice@… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ <<( :dave :worksFor :acme )>> │ :Friendship │ FAIL   │ <<( :dave :worksFor…  │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ :bob                          │ :Person     │ OK     │ Shape passed :bob@:P… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ :carol                        │ :Person     │ FAIL   │ property :knows valu… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ :dave                         │ :Candidate  │ OK     │ Shape passed :dave@:… │
╰───────────────────────────────┴─────────────┴────────┴───────────────────────╯

<<( :alice :knows :bob )>>@:Friendship OK
  Triple term <<( :alice :knows :bob )>> matches <<( :Person :knows :Person )>>

:alice@:Person OK
  Shape passed :alice@:Person

<<( :dave :worksFor :acme )>>@:Friendship FAIL
  <<( :dave :worksFor :acme )>> does not match <<( :Person :knows :Person )>>: its predicate is :worksFor

:bob@:Person OK
  Shape passed :bob@:Person

:carol@:Person FAIL
  :carol does not conform to :Person: property :knows value :bob: the triple has no reifiers (at @:Person~:knows)

:dave@:Candidate OK
  Shape passed :dave@:Candidate
```

Carol does not conform to `:Person`, because her `:knows` triple has no reifier.

## Triple terms

A triple term constraint is a shape expression. The node must be a triple term.

| Syntax | The node must be |
| --- | --- |
| `TRIPLE` | Any triple term. |
| `<<( S P O )>>` or `TRIPLE(S P O)` | A triple term with a subject, a predicate and an object that conform to `S`, `P` and `O`. |
| `ASSERTED TRIPLE` | A triple term, and the graph contains its triple. |
| `NONASSERTED TRIPLE` | A triple term, and the graph does not contain its triple. |

`S` and `O` are shape expressions. `P` is an IRI, a value set such as `[ :knows :likes ]`, or `.` for any predicate. `ASSERTED` and `NONASSERTED` can also be before `<<( S P O )>>`.

`<< S P O >>` is a shape for a reifier. The node must reify a triple term that conforms to `<<( S P O )>>`. In `<< S P O ~ R >>`, the reifier must also conform to `R`.

A value set can contain a triple term. All its parts are RDF terms, for example `[ <<( :alice :knows :bob )>> ]`.

## Reifiers

A reifier block comes after the cardinality of a triple constraint. It gives a shape for the reifiers of each triple:

```shex
:Person {
  :knows IRI {| :source IRI |} ;
  :likes IRI * {| :source IRI |} + {| :rejectedBy IRI |} ?
}
```

A cardinality after a block is the number of reifiers of the block. The default is one reifier. `rudof` puts each reifier in one block, and all the blocks must have a correct number of reifiers. Thus, a triple with a reifier that conforms to no block does not match the triple constraint. If a triple constraint has no blocks, `rudof` ignores the reifiers.

## Triples that the graph does not contain

A reifier can describe a triple that the graph does not contain. Such a triple is *non-asserted*.

| Syntax | Meaning |
| --- | --- |
| `:p V` | A triple in the graph. ShEx has this constraint without RDF 1.2. |
| `NONASSERTED :p V` | A reified triple that is not in the graph. |
| `ASSERTED? :p V` | A choice: all the triples are in the graph, or all of them are non-asserted. |
| `NONASSERTED . V` | Any other non-asserted triple: the shape does not mention its predicate with `NONASSERTED`. |
| `CLOSED NONASSERTED` | The node cannot have other non-asserted triples. |
| `CLOSED ALL` | The same as `CLOSED` and `CLOSED NONASSERTED` together. |
| `EXTRA NONASSERTED :p` | The node can have more non-asserted triples with the property `:p`. |
| `EXTRA ASSERTED? :p` | The same as `EXTRA :p` and `EXTRA NONASSERTED :p` together. |

`CLOSED` and `EXTRA` alone apply only to the triples in the graph.

## Base directions

A language tag in a value set can have a direction. `[ @ar--rtl ]` accepts the strings with the tag `ar` and the direction `rtl`. `[ @ar ]` accepts the strings with the tag `ar`, with any direction or with no direction. The datatype of a string with a direction is `rdf:dirLangString`.

## Shape maps

A shape map can select a triple term, for example `<<( :bob :knows :carol )>>@:Friendship`. A triple pattern can also contain a triple term, and `_` is a wildcard in it. This pattern selects the reifiers of all the `:knows` triples:

```text
{ FOCUS rdf:reifies <<( _ :knows _ )>> }@:Statement
```

## Conversions

`rudof convert` can convert a schema with these features to [CoShaMo](../cli_usage/convert.md#coshamo) and to a UML diagram, and back to ShEx:

```sh
$ rudof convert -m shex -s examples/rdf12/shex/friends.shex -x coshamo
prefixes:
  "": http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ":Person":
    properties:
      ":name": { nodeKind: Literal }
      ":knows": { shape: ":Person", reifiers: { shape: { properties: { ":source": { nodeKind: IRI }, ":since": { datatype: xsd:date, card: 0..1 } } } }, card: 0..* }
  ":Candidate":
    properties:
      nonAsserted :worksFor: { nodeKind: IRI, reifiers: { shape: { properties: { ":source": { nodeKind: IRI } } } } }
  ":Friendship":
    tripleTerm: { subject: { shape: ":Person" }, predicate: ":knows", object: { shape: ":Person" } }
```

The [README of the `coshamo` crate](https://github.com/rudof-project/rudof/blob/master/coshamo/README.md#rdf-12) describes the keys for RDF 1.2.

### To UML

A UML diagram shows these features. For example, this is `claims.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person {
  :name xsd:string ;
  :age xsd:integer {| :certainty xsd:decimal |} ;
  :knows @:Person * {| :source IRI ; :since xsd:date ? |} + ;
  :worksFor @:Company ? {| @:Contract |} ;
  NONASSERTED :worksFor @:Company *
}

:Company { :name xsd:string }

:Contract { :start xsd:date }

:Friendship <<( @:Person :knows @:Person )>>
```

This command draws the diagram:

```sh
rudof convert -s claims.shex -m shex -x uml -r svg --viz-engine graphviz -o claims.svg
```

![The diagram of the schema](../assets/img/uml_rdf12.svg)

- An arrow with reifiers goes through a node `{| |}`, which is the triple. A dashed line joins this node to the box of each reifier. It is similar to an association class in UML.
- An arrow for the non-asserted triples is dashed, and has the word `NONASSERTED`.
- The lines `subject` and `object` join a triple term to its shapes.
- Small reifiers without shapes are text in the box, such as `{| :certainty xsd:decimal |}`.

[From ShEx to UML](../cli_usage/convert.md#from-shex-to-uml) describes all the parts of a diagram. `rudof` can also read the PlantUML text of a diagram, and convert it back to ShEx.

### To SHACL

`rudof convert` can also convert these features to SHACL. For example, `source.shex` has a reifier block:

```shex
PREFIX : <http://example.org/>

:Person {
  :knows IRI * {| :source IRI |} +
}
```

If the reifiers of a triple are in one block with `*` or `+`, the result has `sh:reifierShape`:

```sh
$ rudof convert -m shex -s source.shex -x shacl -r turtle
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Person a sh:NodeShape ;
	sh:property _:b0 .
_:b0 sh:reifierShape _:b1 ;
	sh:path :knows ;
	a sh:PropertyShape ;
	sh:reificationRequired true ;
	sh:nodeKind sh:IRI .
_:b1 a sh:NodeShape ;
	sh:property _:b2 .
_:b2 sh:minCount 1 ;
	sh:path :source ;
	a sh:PropertyShape ;
	sh:nodeKind sh:IRI ;
	sh:maxCount 1 .
```

`rudof` can convert this shapes graph back to ShEx.

SHACL Core does not have the other features. For them, the result has [node expressions](https://www.w3.org/TR/shacl12-node-expr/) in `sh:expression`. A constraint on a non-asserted triple with any predicate also has `sh:sparql`. The validator must support these parts of SHACL 1.2. `rudof shacl-validate` supports them.

## Limits

- In a conversion to SHACL, a shape cannot refer to itself through a node expression. For example, `:S { :says <<( . :p @:S )>> }` gives an error.
- `rudof` cannot convert the node expressions of SHACL back to ShEx.
- The conversions do not support `EXTRA NONASSERTED` in a shape with `NONASSERTED .`.
- The SHACL shapes for `NONASSERTED` test all the nodes of the data for each focus node. This can be slow with large data.
- DCTAP and rdf-config do not have these features. The conversion gives an error.
- The conversion to SPARQL gives an error for `NONASSERTED`. It ignores the reifiers.
- To find the reifiers, `rudof` reads all the `rdf:reifies` triples of the data one time. This can be slow with a large endpoint. `rudof` does it only if the schema has reifier blocks or `NONASSERTED`.

## See also

- [rudof shex-validate](../cli_usage/shex_validate.md)
- [rudof shapemap](../cli_usage/shapemap.md)
- [RDF 1.2 Primer](https://www.w3.org/TR/rdf12-primer/)

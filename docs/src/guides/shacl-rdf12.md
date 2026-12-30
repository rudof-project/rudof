# SHACL for RDF 1.2

SHACL 1.2 can validate triple terms, reifiers and base directions. This page has one small example for each feature. To learn what a triple term or a reifier is, read [RDF 1.2](./rdf12.md) first.

| You want to validate | Use |
| --- | --- |
| That a value is a triple term | [`sh:nodeKind sh:TripleTerm`](#a-value-is-a-triple-term) |
| That a property has one specific triple term | [`sh:hasValue`](#a-specific-triple-term) |
| The parts of a triple term | [`sh:expression` with SPARQL functions](#the-parts-of-a-triple-term) |
| The reifiers of a triple | [`sh:reifierShape`](#reifiers) |
| That each triple has a reifier | [`sh:reificationRequired`](#reifiers) |
| The direction of a text | [`sh:expression` with `sparql:langdir`](#base-directions) |

The files are in [`examples/rdf12`](https://github.com/rudof-project/rudof/tree/master/examples/rdf12). The order of the rows in the results can change between runs.

## A value is a triple term

This is the data `examples/rdf12/shex/says.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :name "Alice" ;
  :says <<( :bob :knows :carol )>> .

:bob :name "Bob" ;
  :says <<( :carol :likes :alice )>> .

:carol :name "Carol" ;
  :says "Hello" .
```

In the shapes `examples/rdf12/shacl/says_shapes.ttl`, each value of `:says` must be a triple term:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :says ;
  sh:property :saysShape .

:saysShape a sh:PropertyShape ;
  sh:path :says ;
  sh:nodeKind sh:TripleTerm .
```

```sh
$ rudof shacl-validate --shapes examples/rdf12/shacl/says_shapes.ttl examples/rdf12/shex/says.ttl -r compact
╭──────────────┬────────┬────────────────────────────────┬───────┬─────────┬──────────────╮
│ Severity     │ Node   │ Component                      │ Path  │ Value   │ Source shape │
├──────────────┼────────┼────────────────────────────────┼───────┼─────────┼──────────────┤
│ sh:Violation │ :carol │ sh:NodeKindConstraintComponent │ :says │ "Hello" │ :saysShape   │
╰──────────────┴────────┴────────────────────────────────┴───────┴─────────┴──────────────╯
```

Carol says `"Hello"`. It is a literal, so it is not valid.

## A specific triple term

`sh:hasValue` accepts a triple term. The shapes `examples/rdf12/shacl/says_carol_shapes.ttl` need somebody who says that Bob knows Carol:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

# Somebody who says that Bob knows Carol
:WitnessShape a sh:NodeShape ;
  sh:targetSubjectsOf :says ;
  sh:property :saysShape .

:saysShape a sh:PropertyShape ;
  sh:path :says ;
  sh:hasValue <<( :bob :knows :carol )>> .
```

```sh
$ rudof shacl-validate --shapes examples/rdf12/shacl/says_carol_shapes.ttl examples/rdf12/shex/says.ttl -r compact
╭──────────────┬────────┬────────────────────────────────┬───────┬───────┬──────────────╮
│ Severity     │ Node   │ Component                      │ Path  │ Value │ Source shape │
├──────────────┼────────┼────────────────────────────────┼───────┼───────┼──────────────┤
│ sh:Violation │ :bob   │ sh:HasValueConstraintComponent │ :says │       │ :saysShape   │
├──────────────┼────────┼────────────────────────────────┼───────┼───────┼──────────────┤
│ sh:Violation │ :carol │ sh:HasValueConstraintComponent │ :says │       │ :saysShape   │
╰──────────────┴────────┴────────────────────────────────┴───────┴───────┴──────────────╯
```

Only Alice says it. Bob and Carol say other things.

`sh:in` also accepts triple terms.

## The parts of a triple term

A [SPARQL function](../cli_usage/shacl_validate.md#sparql-functions-in-node-expressions) can read a part of a triple term:

| Function | Result |
| --- | --- |
| `sparql:isTriple` | `true` if the value is a triple term |
| `sparql:subject` | The subject |
| `sparql:predicate` | The predicate |
| `sparql:object` | The object |

In the shapes `examples/rdf12/shacl/says_knows_shapes.ttl`, the predicate of each triple term must be `:knows`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>

:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :says ;
  sh:property :saysShape .

# Each value is a triple term with the predicate :knows
:saysShape a sh:PropertyShape ;
  sh:path :says ;
  sh:expression [
    sparql:if (
      [ sparql:isTriple [ shnex:var "value" ] ]
      [ sparql:sameTerm ( [ sparql:predicate [ shnex:var "value" ] ] :knows ) ]
      false
    )
  ] .
```

```sh
$ rudof shacl-validate --shapes examples/rdf12/shacl/says_knows_shapes.ttl examples/rdf12/shex/says.ttl -r compact
╭──────────────┬────────┬──────────────────────────────────┬───────┬──────────────────────────┬──────────────╮
│ Severity     │ Node   │ Component                        │ Path  │ Value                    │ Source shape │
├──────────────┼────────┼──────────────────────────────────┼───────┼──────────────────────────┼──────────────┤
│ sh:Violation │ :carol │ sh:ExpressionConstraintComponent │ :says │ "Hello"                  │ :saysShape   │
├──────────────┼────────┼──────────────────────────────────┼───────┼──────────────────────────┼──────────────┤
│ sh:Violation │ :bob   │ sh:ExpressionConstraintComponent │ :says │ <<:carol :likes :alice>> │ :saysShape   │
╰──────────────┴────────┴──────────────────────────────────┴───────┴──────────────────────────┴──────────────╯
```

The predicate of Bob is `:likes`. The value of Carol is not a triple term.

> [!NOTE]
> `sparql:predicate` has an error if its argument is not a triple term. An error stops the validation. Thus, the shape calls `sparql:isTriple` first, in a `sparql:if`.

## Reifiers

In the data `examples/rdf12/shex/works.ttl`, the reifiers describe the jobs:

```turtle
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:alice :name "Alice" ;
  :worksFor :acme ~ :job1 {| :start "2020-01-01"^^xsd:date |} .

:bob :name "Bob" ;
  :worksFor :acme ~ :job2 {| :end "2024-12-31"^^xsd:date |} .

:carol :name "Carol" ;
  :worksFor :acme .
```

The shapes `examples/rdf12/shacl/works_shapes.ttl` have two constraints about the reifiers:

- `sh:reifierShape` gives the shape of each reifier. Here, a job must have a start date.
- `sh:reificationRequired true` says that each triple must have a reifier.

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
$ rudof shacl-validate --shapes examples/rdf12/shacl/works_shapes.ttl examples/rdf12/shex/works.ttl -r compact
╭──────────────┬────────┬────────────────────────────────────┬───────────┬───────┬────────────────╮
│ Severity     │ Node   │ Component                          │ Path      │ Value │ Source shape   │
├──────────────┼────────┼────────────────────────────────────┼───────────┼───────┼────────────────┤
│ sh:Violation │ :carol │ sh:ReifierShapeConstraintComponent │ :worksFor │ :acme │ :worksForShape │
├──────────────┼────────┼────────────────────────────────────┼───────────┼───────┼────────────────┤
│ sh:Violation │ :bob   │ sh:ReifierShapeConstraintComponent │ :worksFor │ :acme │ :worksForShape │
╰──────────────┴────────┴────────────────────────────────────┴───────────┴───────┴────────────────╯
```

- Alice is valid. Her job has a start date.
- Bob is not valid. His job has no start date.
- Carol is not valid. The triple has no reifier.

Without `sh:reificationRequired`, Carol is valid. SHACL uses `sh:reificationRequired` only if the property shape also has `sh:reifierShape`.

### Why a reifier is not valid

The result is about the person: the focus node is `:bob`, and the value is `:acme`. To find the problem in the reifier, write the report in Turtle. It has the results for the reifier in `sh:detail`:

```sh
rudof shacl-validate --shapes examples/rdf12/shacl/works_shapes.ttl examples/rdf12/shex/works.ttl -r turtle
```

This is the part about Bob:

```turtle
_:b2 sh:sourceConstraintComponent sh:ReifierShapeConstraintComponent ;
	sh:detail _:b3 ;
	sh:value <http://example.org/acme> ;
	sh:sourceShape <http://example.org/worksForShape> ;
	sh:focusNode <http://example.org/bob> ;
	sh:resultMessage "Shape http://example.org/worksForShape: the reifier <http://example.org/job2> of the triple with value http://example.org/acme does not conform to node shape http://example.org/JobShape (sh:reifierShape)" ;
	sh:resultPath <http://example.org/worksFor> ;
	a sh:ValidationResult ;
	sh:resultSeverity sh:Violation .
_:b3 sh:sourceConstraintComponent sh:MinCountConstraintComponent ;
	sh:sourceShape <http://example.org/startShape> ;
	sh:focusNode <http://example.org/job2> ;
	sh:resultMessage "MinCount(1) not satisfied" ;
	sh:resultPath <http://example.org/start> ;
	a sh:ValidationResult ;
	sh:resultSeverity sh:Violation .
```

The reifier `:job2` has no value for `:start`.

## Base directions

`sparql:lang` gives the language of a text, and `sparql:langdir` gives its direction. This is the data `examples/rdf12/shex/names.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :name "Alice"@en .

:karim :name "كريم"@ar--rtl .

:salma :name "سلمى"@ar .
```

The shapes `examples/rdf12/shacl/names_shapes.ttl` have a rule. If the language of a name is `ar`, then its direction must be `rtl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>

:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :name ;
  sh:property :nameShape .

# An Arabic name goes from right to left
:nameShape a sh:PropertyShape ;
  sh:path :name ;
  sh:expression [
    sparql:if (
      [ sparql:equals ( [ sparql:lang [ shnex:var "value" ] ] "ar" ) ]
      [ sparql:equals ( [ sparql:langdir [ shnex:var "value" ] ] "rtl" ) ]
      true
    )
  ] .
```

```sh
$ rudof shacl-validate --shapes examples/rdf12/shacl/names_shapes.ttl examples/rdf12/shex/names.ttl -r compact
╭──────────────┬────────┬──────────────────────────────────┬───────┬───────────┬──────────────╮
│ Severity     │ Node   │ Component                        │ Path  │ Value     │ Source shape │
├──────────────┼────────┼──────────────────────────────────┼───────┼───────────┼──────────────┤
│ sh:Violation │ :salma │ sh:ExpressionConstraintComponent │ :name │ "سلمى"@ar │ :nameShape   │
╰──────────────┴────────┴──────────────────────────────────┴───────┴───────────┴──────────────╯
```

The name of Salma has the language `ar`, but it has no direction.

## See also

- [ShEx for RDF 1.2](./shex-rdf12.md)
- [Convert schemas with RDF 1.2](./convert-rdf12.md)
- [rudof shacl-validate](../cli_usage/shacl_validate.md)
- [SHACL 1.2 Core](https://www.w3.org/TR/shacl12-core/)
- [SHACL 1.2 Node Expressions](https://www.w3.org/TR/shacl12-node-expr/)

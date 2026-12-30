# ShEx for RDF 1.2

`rudof` has an extension of ShEx for RDF 1.2. With it, a schema can describe triple terms, reifiers and base directions. To learn what they are, read [RDF 1.2](./rdf12.md) first.

This extension is a proposal. It is not part of the ShEx specification, and it can change.

| You want to describe | Write |
| --- | --- |
| A value that is a triple term | [`:says <<( IRI :knows IRI )>>`](#triple-terms) |
| The reifiers of each triple | [`:worksFor IRI {\| :start xsd:date \|}`](#reifiers) |
| A triple that the graph does not contain | [`NONASSERTED :worksFor IRI`](#triples-that-the-graph-does-not-contain) |
| A text with a direction | [`:name [ @ar--rtl ]`](#base-directions) |

The files of the examples are in [`examples/rdf12`](https://github.com/rudof-project/rudof/tree/master/examples/rdf12). The order of the rows in the results can change between runs.

## Triple terms

In the schema `examples/rdf12/shex/says.shex`, each value of `:says` is a triple term with the predicate `:knows`:

```shex
PREFIX : <http://example.org/>

# A person can say that somebody knows somebody
:Person {
  :name LITERAL ;
  :says <<( IRI :knows IRI )>> *
}
```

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

The shape map `examples/rdf12/shex/says.sm` selects the three people:

```text
:alice@:Person,
:bob@:Person,
:carol@:Person
```

```sh
$ rudof shex-validate -s examples/rdf12/shex/says.shex -m examples/rdf12/shex/says.sm examples/rdf12/shex/says.ttl
╭────────┬─────────┬────────┬──────────────────────────────────────────────────╮
│ Node   │ Shape   │ Status │ Summary                                          │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :alice │ :Person │ OK     │ Shape passed :alice@:Person                      │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :bob   │ :Person │ FAIL   │ property :says value <<( :carol :likes :alice )… │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :carol │ :Person │ FAIL   │ property :says value "Hello" does not conform t… │
╰────────┴─────────┴────────┴──────────────────────────────────────────────────╯

:bob@:Person FAIL
  :bob does not conform to :Person
  └── property :says value <<( :carol :likes :alice )>> does not conform to @:Person~:says/valueExpr
      └── <<( :carol :likes :alice )>> does not match <<( nodekind(IRI) :knows nodekind(IRI) )>>: its predicate is :likes

:carol@:Person FAIL
  :carol does not conform to :Person
  └── property :says value "Hello" does not conform to @:Person~:says/valueExpr
      └── "Hello" does not match <<( nodekind(IRI) :knows nodekind(IRI) )>>: it is not a triple term
```

- Alice is valid.
- Bob is not valid. The predicate of his triple term is `:likes`.
- Carol is not valid. Her value is a literal.

### Syntax of the triple terms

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

In the schema `examples/rdf12/shex/works.shex`, each `:worksFor` triple has a reifier. The block `{| ... |}` is the shape of the reifier:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

# Each :worksFor triple has a start date, and it can have an end date
:Person {
  :name LITERAL ;
  :worksFor IRI * {| :start xsd:date ; :end xsd:date ? |}
}
```

This is the data `examples/rdf12/shex/works.ttl`:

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

```sh
$ rudof shex-validate -s examples/rdf12/shex/works.shex -m examples/rdf12/shex/works.sm examples/rdf12/shex/works.ttl
╭────────┬─────────┬────────┬──────────────────────────────────────────────────╮
│ Node   │ Shape   │ Status │ Summary                                          │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :alice │ :Person │ OK     │ Shape passed :alice@:Person                      │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :bob   │ :Person │ FAIL   │ property :worksFor value :acme: the reifier htt… │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :carol │ :Person │ FAIL   │ property :worksFor value :acme: the triple has…  │
╰────────┴─────────┴────────┴──────────────────────────────────────────────────╯

:bob@:Person FAIL
  :bob does not conform to :Person: property :worksFor value :acme: the reifier http://example.org/job2 does not conform to the shape of any reifier block (at @:Person~:worksFor)

:carol@:Person FAIL
  :carol does not conform to :Person: property :worksFor value :acme: the triple has no reifiers (at @:Person~:worksFor)
```

- Alice is valid. Her job has a start date.
- Bob is not valid. His job has no start date.
- Carol is not valid. The triple has no reifier.

### Number of reifiers

A cardinality after a block is the number of reifiers. The default is one reifier.

| Syntax | Each `:worksFor` triple has |
| --- | --- |
| `:worksFor IRI {\| :source IRI \|}` | Exactly one reifier |
| `:worksFor IRI {\| :source IRI \|} ?` | One reifier or no reifier |
| `:worksFor IRI {\| :source IRI \|} +` | One or more reifiers |
| `:worksFor IRI {\| :source IRI \|} *` | Any number of reifiers |

The cardinality of the property is before the block. In `:worksFor IRI * {| :source IRI |} +`, a person can have many jobs, and each job has one or more reifiers.

### Reuse a shape

A block can refer to a shape:

```shex
:Person { :worksFor IRI * {| @:Job |} }
:Job { :start xsd:date }
```

### Several blocks

A property can have several blocks:

```shex
:Person {
  :likes IRI * {| :source IRI |} + {| :rejectedBy IRI |} ?
}
```

`rudof` puts each reifier in one block, and all the blocks must have a correct number of reifiers. Thus, a triple with a reifier that conforms to no block does not match the triple constraint. If a triple constraint has no blocks, `rudof` ignores the reifiers.

## Triples that the graph does not contain

A reifier can describe a triple that is not in the graph. Such a triple is *non-asserted*. In the schema `examples/rdf12/shex/candidates.shex`, somebody says that a person works for a company:

```shex
PREFIX : <http://example.org/>

# Somebody says that the person works for a company, but the graph does not
:Candidate {
  :name LITERAL ;
  NONASSERTED :worksFor IRI {| :source IRI |}
}
```

This is the data `examples/rdf12/shex/candidates.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :name "Alice" .
<< :alice :worksFor :acme >> :source :web .

:bob :name "Bob" ;
  :worksFor :acme {| :source :web |} .
```

```sh
$ rudof shex-validate -s examples/rdf12/shex/candidates.shex -m examples/rdf12/shex/candidates.sm examples/rdf12/shex/candidates.ttl
╭────────┬────────────┬────────┬───────────────────────────────────────────────╮
│ Node   │ Shape      │ Status │ Summary                                       │
├────────┼────────────┼────────┼───────────────────────────────────────────────┤
│ :alice │ :Candidate │ OK     │ Shape passed :alice@:Candidate                │
├────────┼────────────┼────────┼───────────────────────────────────────────────┤
│ :bob   │ :Candidate │ FAIL   │ property NONASSERTED :worksFor: expected exa… │
╰────────┴────────────┴────────┴───────────────────────────────────────────────╯

:bob@:Candidate FAIL
  :bob does not conform to :Candidate: property NONASSERTED :worksFor: expected exactly 1 value, found 0 (at @:Candidate~:worksFor)
```

Alice is valid. Bob is not valid, because the graph contains his `:worksFor` triple.

### Syntax of the non-asserted triples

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

The schema `examples/rdf12/shex/names.shex` accepts English names, and Arabic names with the direction `rtl`:

```shex
PREFIX : <http://example.org/>

# An English name, or an Arabic name from right to left
:Person {
  :name [ @en @ar--rtl ]
}
```

This is the data `examples/rdf12/shex/names.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :name "Alice"@en .

:karim :name "كريم"@ar--rtl .

:salma :name "سلمى"@ar .
```

```sh
$ rudof shex-validate -s examples/rdf12/shex/names.shex -m examples/rdf12/shex/names.sm examples/rdf12/shex/names.ttl
╭────────┬─────────┬────────┬──────────────────────────────────────────────────╮
│ Node   │ Shape   │ Status │ Summary                                          │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :alice │ :Person │ OK     │ Shape passed :alice@:Person                      │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :karim │ :Person │ OK     │ Shape passed :karim@:Person                      │
├────────┼─────────┼────────┼──────────────────────────────────────────────────┤
│ :salma │ :Person │ FAIL   │ property :name value "سلمى"@ar: Value "سلمى"@ar… │
╰────────┴─────────┴────────┴──────────────────────────────────────────────────╯

:salma@:Person FAIL
  :salma does not conform to :Person: property :name value "سلمى"@ar: Value "سلمى"@ar not in [@en @ar--rtl ] (at @:Person~:name)
```

The name of Salma has the language `ar`, but it has no direction.

A language tag in a value set can have a direction. `[ @ar--rtl ]` accepts the strings with the tag `ar` and the direction `rtl`. `[ @ar ]` accepts the strings with the tag `ar`, with any direction or with no direction. The datatype of a string with a direction is `rdf:dirLangString`.

## All the features in one schema

This example uses the previous features together. This is the schema `examples/rdf12/shex/friends.shex`:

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
│ :bob                          │ :Person     │ OK     │ Shape passed :bob@:P… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ :carol                        │ :Person     │ FAIL   │ property :knows valu… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ :dave                         │ :Candidate  │ OK     │ Shape passed :dave@:… │
├───────────────────────────────┼─────────────┼────────┼───────────────────────┤
│ <<( :dave :worksFor :acme )>> │ :Friendship │ FAIL   │ <<( :dave :worksFor…  │
╰───────────────────────────────┴─────────────┴────────┴───────────────────────╯

<<( :alice :knows :bob )>>@:Friendship OK
  Triple term <<( :alice :knows :bob )>> matches <<( :Person :knows :Person )>>

:alice@:Person OK
  Shape passed :alice@:Person

:bob@:Person OK
  Shape passed :bob@:Person

:carol@:Person FAIL
  :carol does not conform to :Person: property :knows value :bob: the triple has no reifiers (at @:Person~:knows)

:dave@:Candidate OK
  Shape passed :dave@:Candidate

<<( :dave :worksFor :acme )>>@:Friendship FAIL
  <<( :dave :worksFor :acme )>> does not match <<( :Person :knows :Person )>>: its predicate is :worksFor
```

Carol does not conform to `:Person`, because her `:knows` triple has no reifier. Dave does not know Acme, he works for it. Thus the triple term about Dave is not a `:Friendship`.

## Shape maps

A shape map can select a triple term, for example `<<( :bob :knows :carol )>>@:Friendship`. A triple pattern can also contain a triple term, and `_` is a wildcard in it. This pattern selects the reifiers of all the `:knows` triples:

```text
{ FOCUS rdf:reifies <<( _ :knows _ )>> }@:Statement
```

## Conversions

`rudof` can convert these features to CoShaMo, SHACL and UML diagrams. Refer to [Convert schemas with RDF 1.2](./convert-rdf12.md).

## Limits

To find the reifiers, `rudof` reads all the `rdf:reifies` triples of the data one time. This can be slow with a large endpoint. `rudof` does it only if the schema has reifier blocks or `NONASSERTED`.

## See also

- [SHACL for RDF 1.2](./shacl-rdf12.md)
- [rudof shex-validate](../cli_usage/shex_validate.md)
- [rudof shapemap](../cli_usage/shapemap.md)
- [RDF 1.2 Primer](https://www.w3.org/TR/rdf12-primer/)

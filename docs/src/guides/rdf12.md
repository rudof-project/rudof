# RDF 1.2

RDF 1.2 can describe a triple. For example, you can say when Alice started to work for a company, or who says that Bob knows Carol.

This page shows the new parts of RDF 1.2 with small examples. The next pages show how to validate them:

- [ShEx for RDF 1.2](./shex-rdf12.md)
- [SHACL for RDF 1.2](./shacl-rdf12.md)
- [Convert schemas with RDF 1.2](./convert-rdf12.md)

The files of the examples are in the folder [`examples/rdf12`](https://github.com/rudof-project/rudof/tree/master/examples/rdf12). Run the commands from the root folder of the repository.

## Triple terms

A *triple term* is a triple between `<<(` and `)>>`. It can be the object of another triple. This is `examples/rdf12/shex/says.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :name "Alice" ;
  :says <<( :bob :knows :carol )>> .

:bob :name "Bob" ;
  :says <<( :carol :likes :alice )>> .

:carol :name "Carol" ;
  :says "Hello" .
```

Alice says that Bob knows Carol. The graph does not have the triple `:bob :knows :carol`. It only has what Alice says.

SPARQL 1.2 can search in the triple terms. This is `examples/rdf12/says.sparql`:

```sparql
PREFIX : <http://example.org/>

SELECT ?person ?other ?friend WHERE {
  ?person :says <<( ?other :knows ?friend )>> .
}
```

```sh
$ rudof query examples/rdf12/shex/says.ttl -q examples/rdf12/says.sparql
╭───┬─────────┬────────┬─────────╮
│   │ ?person │ ?other │ ?friend │
├───┼─────────┼────────┼─────────┤
│ 1 │ :alice  │ :bob   │ :carol  │
╰───┴─────────┴────────┴─────────╯
```

## Reifiers

A *reifier* is a node that describes a triple. You can write it after the triple:

- `~ :job1` gives a name to the reifier. Without it, the reifier is a blank node.
- `{| ... |}` has the properties of the reifier.

This is `examples/rdf12/shex/works.ttl`. Alice has a job with a start date. Bob has a job with an end date only. The job of Carol has no reifier:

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

`rudof data` shows the triples that this syntax creates. A reifier has the property `rdf:reifies`, and its value is a triple term. The order of the triples can change between runs:

```sh
$ rudof data examples/rdf12/shex/works.ttl
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix : <http://example.org/> .
:bob :worksFor :acme ;
	:name "Bob" .
:carol :worksFor :acme ;
	:name "Carol" .
:job1 <http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies> <<( :alice :worksFor :acme )>> ;
	:start "2020-01-01"^^xsd:date .
:alice :worksFor :acme ;
	:name "Alice" .
:job2 <http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies> <<( :bob :worksFor :acme )>> ;
	:end "2024-12-31"^^xsd:date .
```

In SPARQL, you can use the same syntax. This is `examples/rdf12/works.sparql`:

```sparql
PREFIX : <http://example.org/>

SELECT ?person ?company ?start WHERE {
  ?person :worksFor ?company {| :start ?start |} .
}
```

```sh
$ rudof query examples/rdf12/shex/works.ttl -q examples/rdf12/works.sparql
╭───┬─────────┬──────────┬────────────────────────╮
│   │ ?person │ ?company │ ?start                 │
├───┼─────────┼──────────┼────────────────────────┤
│ 1 │ :alice  │ :acme    │ "2020-01-01"^^xsd:date │
╰───┴─────────┴──────────┴────────────────────────╯
```

## Triples that the graph does not contain

A reifier can describe a triple that is not in the graph. Such a triple is *non-asserted*. Write the triple between `<<` and `>>`:

```turtle
<< :alice :worksFor :acme >> :source :web .
```

The web says that Alice works for Acme. The graph does not say it.

| Turtle | Is the triple `:alice :worksFor :acme` in the graph? | Does it have a reifier? |
| --- | --- | --- |
| `:alice :worksFor :acme .` | Yes | No |
| `:alice :worksFor :acme {\| :source :web \|} .` | Yes | Yes |
| `<< :alice :worksFor :acme >> :source :web .` | No | Yes |

## Base directions

A text with a language can have a *base direction*: `ltr` (left to right) or `rtl` (right to left). Write it after the language:

```turtle
:karim :name "كريم"@ar--rtl .
```

## Draw the data

`rudof data` can draw a graph with triple terms and reifiers. Refer to [Triple terms](../cli_usage/data.md#triple-terms).

## See also

- [RDF 1.2 Primer](https://www.w3.org/TR/rdf12-primer/)
- [rudof data](../cli_usage/data.md)
- [rudof query](../cli_usage/query.md)

# Named graphs

An [RDF dataset](https://www.w3.org/TR/rdf12-concepts/#section-dataset) has one default graph and zero or more named graphs. The name of a graph is an IRI or a blank node.

rudof reads datasets in TriG, N-Quads and JSON-LD, and queries them with SPARQL.

## An example

The file [`courses.trig`](https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/named_graphs/courses.trig) has one graph for each term. The default graph describes the named graphs:

```trig
PREFIX : <http://example.org/>

# The default graph describes the named graphs
:spring2024 :publishedBy :registry .
:autumn2024 :publishedBy :alice .

:spring2024 {
  :alice :name "Alice" ; :enrolledIn :cs101 .
  :bob   :name "Bob"   ; :enrolledIn :cs101 .
}

:autumn2024 {
  :alice :name "Alice" ; :enrolledIn :math201 .
}
```

## Query the named graphs

`GRAPH ?g` looks for the pattern in each named graph:

```sh
$ rudof query -t trig courses.trig -q 'PREFIX : <http://example.org/> SELECT ?g ?person ?course { GRAPH ?g { ?person :enrolledIn ?course } }'
╭───┬─────────────┬─────────┬──────────╮
│   │ ?g          │ ?person │ ?course  │
├───┼─────────────┼─────────┼──────────┤
│ 1 │ :spring2024 │ :alice  │ :cs101   │
├───┼─────────────┼─────────┼──────────┤
│ 2 │ :spring2024 │ :bob    │ :cs101   │
├───┼─────────────┼─────────┼──────────┤
│ 3 │ :autumn2024 │ :alice  │ :math201 │
╰───┴─────────────┴─────────┴──────────╯
```

A query can join the default graph and the named graphs. This query reads only the graphs that `:registry` published:

```sh
$ rudof query -t trig courses.trig -q 'PREFIX : <http://example.org/> SELECT ?person ?course { ?g :publishedBy :registry . GRAPH ?g { ?person :enrolledIn ?course } }'
╭───┬─────────┬─────────╮
│   │ ?person │ ?course │
├───┼─────────┼─────────┤
│ 1 │ :bob    │ :cs101  │
├───┼─────────┼─────────┤
│ 2 │ :alice  │ :cs101  │
╰───┴─────────┴─────────╯
```

`FROM` selects the graphs that are the default graph of the query. With several `FROM`, the default graph has the triples of all of them:

```sh
$ rudof query -t trig courses.trig -q 'PREFIX : <http://example.org/> SELECT ?person ?course FROM :spring2024 FROM :autumn2024 { ?person :enrolledIn ?course }'
╭───┬─────────┬──────────╮
│   │ ?person │ ?course  │
├───┼─────────┼──────────┤
│ 1 │ :bob    │ :cs101   │
├───┼─────────┼──────────┤
│ 2 │ :alice  │ :cs101   │
├───┼─────────┼──────────┤
│ 3 │ :alice  │ :math201 │
╰───┴─────────┴──────────╯
```

`FROM NAMED` selects the named graphs of the query, for `GRAPH`.

Without `GRAPH` and without `FROM`, a query reads only the default graph. So this query has no results:

```sh
$ rudof query -t trig courses.trig -q 'PREFIX : <http://example.org/> SELECT ?person ?course { ?person :enrolledIn ?course }'
No results
```

## Convert a dataset

The formats `trig`, `nquads` and `jsonld` write all the graphs:

```sh
$ rudof data -t trig courses.trig -r trig
@prefix : <http://example.org/> .
:spring2024 :publishedBy :registry .
:autumn2024 :publishedBy :alice .
:autumn2024 {
	:alice :enrolledIn :math201 ;
		:name "Alice" .
}
:spring2024 {
	:bob :name "Bob" ;
		:enrolledIn :cs101 .
	:alice :name "Alice" ;
		:enrolledIn :cs101 .
}
```

The other formats can write only one graph. They write the default graph, and rudof shows a warning.

## Load several files

rudof merges the files that you load. If two files have a graph with the same name, the result has one graph with the triples of both files. A blank node names a node only in its file, but all the graphs of the file share it.

## Limitations

- The validation with ShEx and SHACL, the inference, `rudof node`, the comparison of data, the diagrams and the conversion to property graphs read only the default graph. They show a warning if the data has named graphs.
- rudof does not keep the named graphs that have no triples, for example `:g { }` in TriG.
- The backends are different in the default graph of a query. See [RDF backends](./backends.md#named-graphs).

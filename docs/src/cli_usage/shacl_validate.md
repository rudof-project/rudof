# rudof shacl-validate

RDF data validation in SHACL is a key step for ensuring data quality (correctness and completeness) of a dataset.
We will make use of the [UserShape example in SHACL](https://book.validatingrdf.com/bookHtml011.html#ch050SHACLExample) from the [Validating RDF Data](https://book.validatingrdf.com/) book to demonstrate tha capabilities of the SHACL validator we propose.
For following the examples please download the following [file](https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple_shacl.ttl) from the Github repository.

```sh
curl -o shapes.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/book.ttl
curl -o data.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/book_conformant.ttl
```

The graph from the example is a simple one but will be sufficient for the purposes of this page.
Below you can see the contents of it.

```turtle
:alice a :User;                             #Passes as a :UserShape
       schema:name           "Alice" ;
       schema:gender         schema:Female ;
       schema:knows          :bob .

:bob   a :User;                             #Passes as a :UserShape
       schema:gender         schema:Male ;
       schema:name           "Robert";
       schema:birthDate      "1980-03-10"^^xsd:date .

:carol a :User;                             #Passes as a :UserShape
       schema:name           "Carol" ;
       schema:gender         schema:Female ;
       foaf:name             "Carol" .
```

> For SHACL validation, we can use the generic `validate` command and the specific `shacl-validate` command. The key difference is that the latter is less verbose, as it does not require the `--mode` argument to be specified.

## Using the generic `validate` command
In case you want to use the generic `validate` command, you need to specify the `--mode` argument and a `--schema`.
Refer to the [Example in the book](https://book.validatingrdf.com/bookHtml011.html#ch050GoodRDFGraph) for further details on validation.

> Note that the data graph is conforming against the shapes. And as such, a conforming Validation Report; e.g a Report with no Validation Results, is going to be generated.

```sh
rudof validate -M shacl -f turtle --schema shapes.ttl data.ttl
```

## Using the specific `shacl-validate` command
In case you want to use the specific `shacl-validate` command, you need to specify the `--shapes`.
This is because of the naming conventions in the SHACL Recommendation, where schemas (ShEx) are called shapes (SHACL).

> Expect the same result as in the previous case.

```sh
rudof shacl-validate --shapes shapes.ttl data.ttl
```

## Non-conforming datasets
In case you want to try a non-conforming dataset, you can always download the one that is provided in the examples.

```sh
curl -o non-conformant.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/book_non-conformant.ttl
```

Which is the simple graph below.

```Turtle
:dave  a :User ;                        #Fails as a :UserShape
       schema:name       "Dave";
       schema:gender     :Unknown ;
       schema:birthDate  1980 ;
       schema:knows      :grace .

:emily a :User ;                        #Fails as a :UserShape
       schema:name       "Emily", "Emilee";
       schema:gender     schema:Female .

:frank a :User ;                        #Fails as a :UserShape
       foaf:name         "Frank" ;
       schema:gender     schema:Male .

_:x    a :User;                         #Fails as a :UserShape
       schema:name       "Unknown" ;
       schema:gender     schema:Male ;
       schema:knows      _:x .
```

We can perform the validation of the aforementioned graph against the same shape as in the previous examples using the specific `shacl-validate` command.
Refer to the [Example in the book](https://book.validatingrdf.com/bookHtml011.html#ch050SHACLBadDataGraph) for further details on validation.

> Expect a Report containing 6 different results. One per fault that was found by the SHACL processor.

```sh
rudof shacl-validate --shapes shapes.ttl non-conformant.ttl
```

## Controlling what the report contains
By default, a validation report lists every violation but no explanation of *why* the
conforming nodes conform. Two flags change that:

```sh
rudof shacl-validate --shapes shapes.ttl data.ttl --no-errors
rudof shacl-validate --shapes shapes.ttl data.ttl --with-evidences
```

- `--no-errors` drops the per-violation detail from the report, keeping only the overall
  conforms/does-not-conform verdict. Useful when you only need the boolean and want a
  smaller report.
- `--with-evidences` adds the opposite information: for every `(node, shape)` pair that
  *does* conform, a record of why. Off by default, since most validation runs only care
  about failures.

The two are independent, so all four combinations are available (default: errors only). In
the `-r details`/`-r compact` table output, evidence rows are marked **`Conforms`** in green
(rather than a severity) and sit alongside the violation rows, so a report with
`--with-evidences` tells the full story — what failed and what didn't — in one table.

With `--with-evidences`, evidence is recorded at two granularities: one entry per constraint
a node satisfies (`sh:datatype`, `sh:minCount`, ...) *and* one summary entry per shape it
conforms to as a whole (e.g. "conforms to `:PersonShape`"). That's a lot of rows for a shape
with several constraints — `--evidences-shapes-only` keeps just the per-shape summaries:

```sh
rudof shacl-validate --shapes shapes.ttl data.ttl --with-evidences --evidences-shapes-only
```

It has no effect without `--with-evidences`, and never affects violations.

These keys can be set persistently in `rudof.toml` — see [`[shacl]`](../references/config.md#shacl--shacl-validation) in the config reference.

## Show the triples that the validation reads
Use `--statistics` to show these numbers:

- The number of triples that the validation reads. This number includes duplicates.
- The number of distinct triples.
- The number of valid triples and the number of invalid triples. Refer to [Extract the valid and invalid subgraphs](#extract-the-valid-and-invalid-subgraphs).

Use `--visited <FILE>` to write the triples that the validation reads to a file. The default format is `turtle`. To change the format, use `--visited-format`. A Turtle output declares the prefixes of the data.

`--statistics`, `--visited`, `--valid` and `--invalid` operate only with the native engine. With `--mode sparql`, the validation fails.

The numbers do not include these data:

- The data that the engine reads with SPARQL queries (`sh:sparql` constraints).
- The data that `--fetch-strategy by-shape` gets before the validation.

```sh
$ rudof shacl-validate --shapes examples/book.ttl examples/book_conformant.ttl --statistics --visited read.ttl
No Errors found
Triples read: 12 (distinct: 11)
```

> [!NOTE]
> `--validated-graph` and `--validated-graph-format` are the old names of `--visited` and `--visited-format`. You can continue to use the old names.

### Extract the valid and invalid subgraphs

The triples that the validation reads can include triples of focus nodes that do not conform. Use these options to write only a part of the triples:

- `--valid <FILE>` writes the valid subgraph to a file.
- `--invalid <FILE>` writes the invalid subgraph to a file.

The valid subgraph contains these triples:

- The triples that the validation reads to check a conformant `(focus node, shape)` pair of a shape with targets.
- The valid triples of each pair that a conformant pair relies on: its property shapes, and the shapes of its `sh:node`, `sh:and`, `sh:or`, `sh:xone` and `sh:qualifiedValueShape` constraints. This rule applies again to these pairs.
- The triples that select a conformant focus node as a target, for example its `rdf:type` triple for `sh:targetClass`.

The valid subgraph does not contain these triples:

- The triples of a pair that does not conform, and of the pairs that only it relies on.
- The triples that the validator examines for a `sh:not` constraint, as the shape inside it does not conform.

The invalid subgraph contains the triples that the validation reads and that are not in the valid subgraph. Thus, each triple that the validation reads is in one of the two subgraphs. If the validation reads a triple for a conformant pair, the triple is valid. This is also true when the validator reads the same triple for a pair that does not conform.

To tell the pairs apart, the validation checks the focus nodes one at a time and the shapes one after the other, instead of in parallel, when it computes the subgraphs (with `--valid`, `--invalid` or `--statistics`). The report is the same.

Each output has a format option: `--visited-format`, `--valid-format` and `--invalid-format`. The default format is `turtle`. A Turtle output declares the prefixes of the data. The `validate` command with `-M shacl` has the same options.

```sh
$ rudof shacl-validate --shapes shapes.ttl data.ttl --valid valid.ttl --invalid invalid.nt --invalid-format ntriples
```

## Which shape caused a violation
Each validation result names, in `sh:sourceShape`, the shape whose constraint failed. That
is the shape that declares the constraint, not the shape it refers to: if a property shape
of `:S` says `sh:node :T` and a value doesn't conform to `:T`, the result's source shape is
that property shape (a blank node, unless you give it an IRI), as the SHACL specification
requires.

To see *why* the value doesn't conform to `:T`, the results that made it fail are attached
to the result as `sh:detail`, each with its own focus node and source shape. rudof does this
for `sh:node`, `sh:and`, `sh:or` and `sh:xone`. For example, with these shapes:

```turtle
:S a sh:NodeShape ;
   sh:targetNode :a ;
   sh:property [ sh:path :p ; sh:node :T ] .

:T a sh:NodeShape ;
   sh:property [ sh:path :p ; sh:hasValue :c ] .
```

and the data `:a :p :b . :b :p :a .`, the report (`-r turtle`) contains:

```turtle
[ a sh:ValidationResult ;
  sh:focusNode :a ;
  sh:resultPath :p ;
  sh:value :b ;
  sh:sourceConstraintComponent sh:NodeConstraintComponent ;
  sh:sourceShape _:b2 ;                 # the property shape of :S
  sh:detail [
    a sh:ValidationResult ;
    sh:focusNode :b ;
    sh:resultPath :p ;
    sh:sourceConstraintComponent sh:HasValueConstraintComponent ;
    sh:sourceShape _:b4                 # the property shape of :T
  ]
] .
```

In the default `-r details` table, the nested results are listed under "Caused by
(sh:detail)" in the Details column. Nested results do not have details of their own, so a
chain of `sh:node` references shows one level of causes and the report stays small for long
chains.

## Recursive shapes
A shape may reference itself, directly or through other shapes — for example, a `Person`
shape whose `knows` property must itself point to a `Person`. Validating such a shape
against data that actually contains a cycle (`:alice knows :bob`, `:bob knows :alice`)
needs a rule for what happens when validation comes back around to a node it's already in
the middle of checking. `--recursion-semantics` picks that rule:

```sh
rudof shacl-validate --shapes recursive-shapes.ttl data.ttl --recursion-semantics lfp
rudof shacl-validate --shapes recursive-shapes.ttl data.ttl --recursion-semantics gfp
rudof shacl-validate --shapes recursive-shapes.ttl data.ttl --recursion-semantics none
```

- `lfp` (least fixed point, the default) assumes a node caught in a cycle does **not** conform unless
  that can be shown without relying on the cycle. A cycle with no independent way to
  ground it — like `:alice`/`:bob` above, if nothing else establishes either of them as a
  `Person` — ends up **not** conforming.
- `gfp` (greatest fixed point) assumes a node caught in a cycle **does** conform, as long as that assumption
  doesn't contradict anything else in the shape. The same cycle then **conforms**.
- `none` rejects the shapes graph outright, as soon as it's loaded, before any data is
  even checked:

  ```sh
  $ rudof shacl-validate --shapes recursive-shapes.ttl data.ttl --recursion-semantics none
  Error: SHACL error: ... Dependency graph has cycles: [_:b0, :Person]
  ```

A shape with no cycles in it validates identically under all three, so there's no harm in
leaving `--recursion-semantics` unset unless you actually have a recursive shape.

`cautious` and `brave`, the names these modes had up to 0.3.26, are still accepted as
aliases of `lfp` and `gfp`.

### Recursion and negation

A cycle built only from monotonic constraints (`sh:and`, `sh:or`, `sh:node`, `sh:property`,
`sh:minCount`, `sh:closed`, and similar) is always safe under `lfp`/`gfp`. A cycle
that also carries a negating constraint (`sh:not`, `sh:xone`, `sh:qualifiedMaxCount`,
`sh:qualifiedValueShapesDisjoint`) needs one more condition, *stratification*: every negating
constraint in the cycle must target a shape that doesn't itself depend on any recursion —
directly or transitively. Such a shape can always be resolved on its own, independently of
the cycle it's negated from, so there's no ordering problem. A schema like this:

```turtle
:PersonShape a sh:NodeShape ;
    sh:targetClass :Person ;
    sh:not :RobotShape ;                       # RobotShape is unrelated to the recursion
    sh:property [ sh:path :knows ; sh:node :PersonShape ] .

:RobotShape a sh:NodeShape ;
    sh:property [ sh:path :isRobot ; sh:hasValue true ] .
```

compiles and validates normally under both `lfp` and `gfp`: `sh:not :RobotShape` is
checked exactly as it would be outside any cycle, and the recursive `:knows` property is
still resolved per the chosen semantics.

What's still rejected, under every `--recursion-semantics` value including `gfp`, is a
negating constraint that reaches back into a cycle — its own, or a different recursive
shape's. There's no order left to evaluate it in: whichever fixpoint gets picked for the
negated shape, the negation's own meaning stops being simple to define. Use `rudof shacl -s
shapes.ttl -r internal` to see how each shape in a schema is classified — *not recursive*,
*positive recursive*, *stratified recursive*, or *non-stratified recursive* — including which
ones would need this to be resolved.

## Validating against a SPARQL endpoint

With an endpoint, rudof reads only the data the validation needs, through a cache, so that
no lookup is sent twice. (Data in memory is first indexed by class, but over an endpoint that
would ask for every triple, so it is skipped.) `--fetch-strategy` selects how the data is
fetched:

- `on-demand` (the default) fetches the data of each focus node when the validation needs
  it: about one request per focus node and path. Use it to validate a few nodes.
- `by-shape` fetches the data shape by shape before the validation starts, following the
  approach of Corman, Florenzano, Reutter and Savković, [*Validating SHACL constraints over a
  SPARQL endpoint*](https://jreutter.ing.uc.cl/SHACL_19.pdf) (ISWC 2019).
  rudof starts from the shapes with targets and moves to the shapes they reference, breadth
  first. For each shape, one query fetches the data of up to 50 nodes, so the number of
  queries depends on the shapes and not on the number of nodes. Use it to validate many
  nodes.

```sh
rudof shacl-validate -s shapes.ttl -e wikidata --fetch-strategy by-shape
```

The bindings take the same option: `rudof.validate_shacl(fetch_strategy=ShaclFetchStrategy.ByShape)`
in Python, and `await rudof.validateShaclAsync("native", "by-shape")` in WebAssembly.

In a test with 40 focus nodes and a recursive shape, `on-demand` sent 124 queries and
`by-shape` sent 6. Both give the same report as validating the same data in memory.

`by-shape` differs from the paper in two ways:

- Each query is restricted, with `VALUES`, to the nodes the validation can reach: the
  targets, then the values of their paths, and so on. The paper's queries range over the whole
  graph, which is impractical on an endpoint the size of Wikidata.
- rudof's own engine validates the fetched data in memory, instead of the paper's rule
  saturation. It applies the same semantics for recursive shapes (see `--recursion-semantics`),
  supports every constraint component, and gives the full report. Data the prefetch did not
  anticipate (for example deeper than `prefetch_max_rounds` shape references, or read by a
  SPARQL-based constraint) is fetched on demand, so the result does not change.

The targets themselves are still found with one query per target declaration: for
`sh:targetClass`, all the instances of the class. On a large endpoint, prefer `sh:targetNode`
or a narrow class. The `[shacl]` keys `fetch_strategy`, `prefetch_batch_size` and
`prefetch_max_rounds` set the same options in a config file (see the
[config reference](../references/config.md#shacl--shacl-validation)).

## Options

```text
$ rudof shacl-validate --help
Validate RDF data using SHACL shapes

Usage: rudof shacl-validate [OPTIONS] [DATA]...

Arguments:
  [DATA]...


Options:
  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg]

      --base-data <IRI>
          Base IRI (used to resolve relative IRIs in RDF data)

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -s, --shapes <INPUT>
          Shapes graph: file, URI or -, if not set, it assumes the shapes come from the data

  -f, --shapes-format <FORMAT>
          Shapes file format

          [default: turtle]
          [possible values: internal, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, json]

      --base-shapes <IRI>
          Base IRI (used to resolve relative IRIs in Shapes)

  -m, --mode <MODE>
          Validation mode. `native` usually used with the in-memory store and `sparql` is intended for remote SPARQL endpoints and Qlever.

          [default: native]
          [possible values: native, sparql]

  -r, --result-format <FORMAT>
          Output result format

          [default: details]
          [possible values: details, turtle, ntriples, rdfxml, trig, n3, nquads, minimal, compact, json, csv]

      --sort_by <SORT_MODE>
          Sort result by

          [default: severity]
          [possible values: severity, node, component, value, path, sourceshape, details]

      --no-errors
          Don't retain violations in the validation report (default: violations are kept)

      --with-evidences
          Also retain evidence for why (node, shape) pairs conform (default: not kept)

      --evidences-shapes-only
          With --with-evidences: keep only the per-shape summary (e.g. "conforms to :PersonShape"), dropping the finer per-constraint-component evidence (default: keep everything). No effect without --with-evidences.

      --recursion-semantics <MODE>
          Whether to accept a shapes graph with a recursive (cyclic) shape reference, and how to resolve it: `lfp` (least fixed point, default) accepts it and assumes a node caught in the cycle does NOT conform unless proven otherwise; `gfp` (greatest fixed point) accepts it and assumes such a node DOES conform as long as that's self-consistent; `none` rejects it outright

          [possible values: none, lfp, gfp]

      --fetch-strategy <STRATEGY>
          How to fetch the data of a SPARQL endpoint (-e/--endpoint): `on-demand` (default) fetches each focus node's data when the validation needs it; `by-shape` fetches the data shape by shape before validating, many nodes per query (Corman et al., "Validating SHACL constraints over a SPARQL endpoint", ISWC 2019). No effect on data in memory

          [possible values: on-demand, by-shape]

      --statistics
          Print how many triples the validation read, how many of them are distinct, and how many are valid and invalid

      --visited <FILE>
          Write all the triples that the validation reads to FILE

      --visited-format <FORMAT>
          RDF format of the --visited file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg]

      --valid <FILE>
          Write the valid subgraph to FILE: the triples that the validation reads for the conformant focus node/shape pairs

      --valid-format <FORMAT>
          RDF format of the --valid file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg]

      --invalid <FILE>
          Write the invalid subgraph to FILE: the triples that the validation reads and that are not valid

      --invalid-format <FORMAT>
          RDF format of the --invalid file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg]

  -c, --config-file <FILE>
          Config file name

  -o, --output-file <FILE>
          Output file name, default = terminal

      --force-overwrite
          Force overwrite to output file if it already exists

      --backend <BACKEND>
          Choose which backend to load the input into.

          - `memory` (default): parse into an in-process oxrdf::Graph. - `qlever`: launch a local QLever Docker container and index the input on disk. Requires the binary to be built with the `qlever` feature. - `lbug`: the connected LadybugDB property graph database (see `rudof connect`). Accepted here but not yet functional: rudof can derive a property graph from RDF (`load`/`ddl`) but cannot yet read one back out as RDF triples. - `endpoint=<URL_OR_NAME>`: query an external SPARQL endpoint by URL or by the name of an endpoint registered in the TOML config. See also the `--endpoint` / `-e` shortcut.

  -e, --endpoint <URL_OR_NAME>
          Shortcut for `--backend endpoint=<URL_OR_NAME>`.

          Accepts either a full SPARQL endpoint URL or the name of an endpoint registered in the TOML config. Mutually exclusive with `--backend`.

      --min-request-interval <MS>
          Minimum milliseconds between two requests to the SPARQL endpoint (-e/--endpoint only); default: the endpoint's configured value, else 1100 for remote hosts and 0 for localhost

      --max-concurrent-requests <N>
          Maximum requests in flight at once to the SPARQL endpoint (-e/--endpoint only); default 1

      --max-nodes-per-query <N>
          Maximum nodes fetched per SPARQL query when prefetching a shapemap's nodes (-e/--endpoint only); 1 disables batching; default 20

      --qlever-index-dir <DIR>
          Directory for the QLever on-disk index, overriding `[rdf.qlever] index_dir` from the TOML config.

          Only meaningful with `--backend qlever`. Naming a directory explicitly is how you find out (and share) where an index lives: pass the same directory again — from this machine or another rudof session pointed at the same path (e.g. a shared/mounted volume) — and the idempotent build step is skipped, going straight to serving. When unset, rudof resolves a per-input fingerprinted path under the platform cache dir and logs it at startup.

  -h, --help
          Print help (see a summary with '-h')
```

## See also

- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

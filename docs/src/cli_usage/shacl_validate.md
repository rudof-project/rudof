# rudof shacl-validate

`rudof shacl-validate` validates RDF data with SHACL shapes.

The examples use the [UserShape example](https://book.validatingrdf.com/bookHtml011.html#ch050SHACLExample) of the book [Validating RDF Data](https://book.validatingrdf.com/). Download the files to follow them:

```sh
curl -o shapes.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/book.ttl
curl -o data.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/book_conformant.ttl
curl -o non-conformant.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/book_non-conformant.ttl
```

## Data that conforms

The file `shapes.ttl` has the shape `:UserShape`. The listings on this page do not show the prefixes:

```turtle
:UserShape a sh:NodeShape;
   sh:targetClass :User ;
   sh:property [                  # Blank node 1
    sh:path     schema:name ;
    sh:minCount 1;
    sh:maxCount 1;
    sh:datatype xsd:string ;
  ] ;
  sh:property [                   # Blank node 2
   sh:path schema:gender ;
   sh:minCount 1;
   sh:maxCount 1;
   sh:or (
    [ sh:in (schema:Male schema:Female) ]
    [ sh:datatype xsd:string]
   )
  ] ;
  sh:property [                   # Blank node 3
   sh:path     schema:birthDate ;
   sh:maxCount 1;
   sh:datatype xsd:date ;
  ] ;
  sh:property [                   # Blank node 4
   sh:path     schema:knows ;
   sh:nodeKind sh:IRI ;
   sh:class    :User ;
  ] .
```

The file `data.ttl` has three users:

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

This command validates the users:

```sh
$ rudof shacl-validate --shapes shapes.ttl data.ttl
No Errors found
```

## Data that does not conform

The file `non-conformant.ttl` has users with errors:

```turtle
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

The report has one row for each error. `-r compact` gives a smaller table:

```sh
$ rudof shacl-validate --shapes shapes.ttl non-conformant.ttl -r compact
╭──────────────┬────────┬────────────────────────────────┬──────────────────┬─────────────────────┬──────────────╮
│ Severity     │ Node   │ Component                      │ Path             │ Value               │ Source shape │
├──────────────┼────────┼────────────────────────────────┼──────────────────┼─────────────────────┼──────────────┤
│ sh:Violation │ _:x    │ sh:NodeKindConstraintComponent │ schema:knows     │ _:x                 │ _:…          │
├──────────────┼────────┼────────────────────────────────┼──────────────────┼─────────────────────┼──────────────┤
│ sh:Violation │ :dave  │ sh:DatatypeConstraintComponent │ schema:birthDate │ "1980"^^xsd:integer │ _:…          │
├──────────────┼────────┼────────────────────────────────┼──────────────────┼─────────────────────┼──────────────┤
│ sh:Violation │ :dave  │ sh:OrConstraintComponent       │ schema:gender    │ :Unknown            │ _:…          │
├──────────────┼────────┼────────────────────────────────┼──────────────────┼─────────────────────┼──────────────┤
│ sh:Violation │ :dave  │ sh:ClassConstraintComponent    │ schema:knows     │ :grace              │ _:…          │
├──────────────┼────────┼────────────────────────────────┼──────────────────┼─────────────────────┼──────────────┤
│ sh:Violation │ :emily │ sh:MaxCountConstraintComponent │ schema:name      │                     │ _:…          │
├──────────────┼────────┼────────────────────────────────┼──────────────────┼─────────────────────┼──────────────┤
│ sh:Violation │ :frank │ sh:MinCountConstraintComponent │ schema:name      │                     │ _:…          │
╰──────────────┴────────┴────────────────────────────────┴──────────────────┴─────────────────────┴──────────────╯
```

The default format, `details`, also has a column that explains each error. To get the report as RDF, use `-r turtle` or another RDF format. For CSV, use `-r csv`.

The source shapes of this example are blank nodes. The table above shows them as `_:…`, because their labels are long.

## Use the generic command

The [`validate`](./validate.md) command does the same with `-M shacl`. The option for the shapes is `--schema`, and you must give its format:

```sh
$ rudof validate -M shacl -f turtle --schema shapes.ttl data.ttl
No Errors found
```

## Select what the report contains

By default, the report lists the errors. It does not list the nodes that conform. Two options change this:

- `--no-errors` removes the list of errors. The report says only if the data conforms.
- `--with-evidences` adds the nodes that conform, and why. In the tables, these rows have `Conforms` instead of a severity.

You can use the two options together.

```sh
$ rudof shacl-validate --shapes shapes.ttl non-conformant.ttl --no-errors
Does not conform (violation details were not retained; set store_errors = true to see them)
```

With `--with-evidences`, rudof records evidence at two levels:

- One entry for each constraint that a node satisfies (`sh:datatype`, `sh:minCount` and others).
- One summary entry for each shape that the node conforms to, for example "conforms to `:PersonShape`".

A shape with several constraints gives many rows. `--evidences-shapes-only` keeps only the summary entries:

```sh
$ rudof shacl-validate --shapes shapes.ttl data.ttl --with-evidences --evidences-shapes-only -r compact
╭──────────┬────────┬────────────┬──────┬───────┬──────────────╮
│ Severity │ Node   │ Component  │ Path │ Value │ Source shape │
├──────────┼────────┼────────────┼──────┼───────┼──────────────┤
│ Conforms │ :alice │ :UserShape │      │       │              │
├──────────┼────────┼────────────┼──────┼───────┼──────────────┤
│ Conforms │ :bob   │ :UserShape │      │       │              │
├──────────┼────────┼────────────┼──────┼───────┼──────────────┤
│ Conforms │ :carol │ :UserShape │      │       │              │
╰──────────┴────────┴────────────┴──────┴───────┴──────────────╯
```

This option has no effect without `--with-evidences`, and it does not change the errors.

You can set these keys in `rudof.toml`. See [`[shacl]`](../references/config.md#shacl--shacl-validation) in the configuration reference.

## Blank nodes as values
`sh:hasValue` and `sh:in` accept blank nodes. This is useful if one file has the shapes and the data.
In the file `addresses.ttl`, the address of each employee must be the node of the office:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:EmployeeShape a sh:NodeShape ;
  sh:targetClass :Employee ;
  sh:property :addressShape .

:addressShape a sh:PropertyShape ;
  sh:path :address ;
  sh:hasValue _:office .

:alice a :Employee ; :address _:office .
:bob a :Employee ; :address _:home .

_:office :city "Oviedo" .
_:home :city "Gijon" .
```

Bob has another address:

```sh
$ rudof shacl-validate addresses.ttl -r compact
╭──────────────┬──────┬────────────────────────────────┬──────────┬───────┬───────────────╮
│ Severity     │ Node │ Component                      │ Path     │ Value │ Source shape  │
├──────────────┼──────┼────────────────────────────────┼──────────┼───────┼───────────────┤
│ sh:Violation │ :bob │ sh:HasValueConstraintComponent │ :address │       │ :addressShape │
╰──────────────┴──────┴────────────────────────────────┴──────────┴───────┴───────────────╯
```

A label, such as `_:office`, names a node only inside its file. If the shapes and the data are in different files, `_:office` in one file is not `_:office` in the other file. Use IRIs in this case.

You can also give the same file two times, as shapes and as data. Then the blank nodes are the same ones.

## Sort the results
The tables show the most severe results first. The results with the same severity are in the order of their nodes.
The rows that conform are the last ones.
`--sort_by` selects another column, for example the constraint component:

```sh
$ rudof shacl-validate --shapes examples/shacl12/alternatives_shapes.ttl examples/shacl12/alternatives_data.ttl -r compact --sort_by component
╭──────────────┬──────┬────────────────────────────────┬────────────┬─────────────────────┬─────────────────╮
│ Severity     │ Node │ Component                      │ Path       │ Value               │ Source shape    │
├──────────────┼──────┼────────────────────────────────┼────────────┼─────────────────────┼─────────────────┤
│ sh:Violation │ :bob │ sh:ClassConstraintComponent    │ :worksFor  │ :alice              │ :worksForShape  │
├──────────────┼──────┼────────────────────────────────┼────────────┼─────────────────────┼─────────────────┤
│ sh:Violation │ :bob │ sh:DatatypeConstraintComponent │ :birthDate │ "1980"^^xsd:integer │ :birthDateShape │
╰──────────────┴──────┴────────────────────────────────┴────────────┴─────────────────────┴─────────────────╯
```

The values are `severity`, `node`, `component`, `value`, `path`, `sourceshape` and `details`.
Numbers are in the order of their value, so `9` is before `10`.
If two rows have the same value, the other columns decide their order.
This option only changes the formats `compact` and `details`.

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
$ rudof shacl-validate --shapes shapes.ttl data.ttl --statistics --visited read.ttl
No Errors found
Triples read: 12 (distinct: 11)
Valid triples: 11
Invalid triples: 0
```

> [!NOTE]
> `--validated-graph` and `--validated-graph-format` are the old names of `--visited` and `--visited-format`. You can continue to use the old names.

### Extract the valid and invalid subgraphs

The triples that the validation reads can include triples of focus nodes that do not conform. Use these options to write only a part of the triples:

- `--valid <FILE>` writes the valid subgraph to a file.
- `--invalid <FILE>` writes the invalid subgraph to a file.

The valid subgraph contains these triples:

- The triples that the validation reads to check a conformant `(focus node, shape)` pair of a shape with targets.
- The valid triples of each pair that a conformant pair depends on. These are its property shapes, and the shapes of its `sh:node`, `sh:and`, `sh:or`, `sh:xone` and `sh:qualifiedValueShape` constraints. The same rule applies again to these pairs.
- The triples that select a conformant focus node as a target, for example its `rdf:type` triple for `sh:targetClass`.

The valid subgraph does not contain these triples:

- The triples of a pair that does not conform, and of the pairs that only it relies on.
- The triples that the validator examines for a `sh:not` constraint, as the shape inside it does not conform.

The invalid subgraph contains the triples that the validation reads and that are not in the valid subgraph. Thus, each triple that the validation reads is in one of the two subgraphs. If the validation reads a triple for a conformant pair, the triple is valid. This is also true when the validator reads the same triple for a pair that does not conform.

To compute the subgraphs (with `--valid`, `--invalid` or `--statistics`), the validation must tell the pairs apart. So it validates the focus nodes one at a time and the shapes one after the other, not in parallel. The report is the same.

Each output has a format option: `--visited-format`, `--valid-format` and `--invalid-format`. The default format is `turtle`. A Turtle output declares the prefixes of the data. The `validate` command with `-M shacl` has the same options.

```sh
rudof shacl-validate --shapes shapes.ttl non-conformant.ttl --valid valid.ttl --invalid invalid.nt --invalid-format ntriples
```

## Which shape caused a violation
Each validation result names the shape whose constraint failed, in `sh:sourceShape`. This is the shape that declares the constraint, not the shape that the constraint refers to. For example, a property shape of `:S` has `sh:node :T`, and a value does not conform to `:T`. Then the source shape of the result is that property shape, as the SHACL specification requires. It is a blank node, unless you give it an IRI.

The result also explains why the value does not conform to `:T`. rudof attaches the results that made it fail as `sh:detail`, each with its own focus node and source shape. rudof does this for `sh:node`, `sh:and`, `sh:or` and `sh:xone`. For example, with these shapes:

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

In the default `-r details` table, the nested results are in the Details column, under "Caused by (sh:detail)". Nested results have no details of their own. So a chain of `sh:node` references shows one level of causes, and the report stays small for long chains.

## Recursive shapes

A shape can refer to itself, directly or through other shapes. For example, this is `recursive-shapes.ttl`. Each value of `:knows` must also conform to `:Person`:

```turtle
prefix :    <http://example.org/>
prefix sh:  <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :PersonName , :PersonKnows .

:PersonName sh:path :name ;
  sh:datatype xsd:string ;
  sh:minCount 1 .

:PersonKnows sh:path :knows ;
  sh:node :Person .
```

In `friends.ttl`, Alice knows Bob and Bob knows Alice:

```turtle
prefix : <http://example.org/>

:alice a :Person ; :name "Alice" ; :knows :bob .
:bob   a :Person ; :name "Bob"   ; :knows :alice .
```

To validate `:alice`, rudof must validate `:bob`. To validate `:bob`, it must validate `:alice` again. `--recursion-semantics` sets the rule for this cycle:

- `lfp` (least fixed point, the default): a node in a cycle does not conform, unless rudof can show it without the cycle.
- `gfp` (greatest fixed point): a node in a cycle conforms, unless it has another error.
- `none`: recursive shapes are an error.

With `lfp`, the two people do not conform:

```sh
$ rudof shacl-validate --shapes recursive-shapes.ttl friends.ttl -r compact --recursion-semantics lfp
╭──────────────┬────────┬────────────────────────────┬────────┬────────┬──────────────╮
│ Severity     │ Node   │ Component                  │ Path   │ Value  │ Source shape │
├──────────────┼────────┼────────────────────────────┼────────┼────────┼──────────────┤
│ sh:Violation │ :alice │ sh:NodeConstraintComponent │ :knows │ :bob   │ :PersonKnows │
├──────────────┼────────┼────────────────────────────┼────────┼────────┼──────────────┤
│ sh:Violation │ :bob   │ sh:NodeConstraintComponent │ :knows │ :alice │ :PersonKnows │
╰──────────────┴────────┴────────────────────────────┴────────┴────────┴──────────────╯
```

With `gfp`, they conform:

```sh
$ rudof shacl-validate --shapes recursive-shapes.ttl friends.ttl -r compact --recursion-semantics gfp
No Errors found
```

With `none`, rudof does not validate the data:

```sh
$ rudof shacl-validate --shapes recursive-shapes.ttl friends.ttl --recursion-semantics none
Error: SHACL error: Failed to parse SHACL schema from 'recursive-shapes.ttl' with format 'turtle': Dependency graph has cycles: [:Person, :PersonKnows]
```

If the shapes are recursive, rudof also writes warnings to stderr. The outputs above do not show them.

Without recursive shapes, the three values give the same result.

`cautious` and `brave` are the old names of `lfp` and `gfp`. You can continue to use them.

### Recursion and negation

A cycle that has only monotonic constraints (`sh:and`, `sh:or`, `sh:node`, `sh:property`, `sh:minCount`, `sh:closed` and similar) is always safe with `lfp` and `gfp`.

A cycle with a negating constraint (`sh:not`, `sh:xone`, `sh:qualifiedMaxCount`, `sh:qualifiedValueShapesDisjoint`) needs one more condition, stratification. Every negating constraint in the cycle must point to a shape that does not depend on recursion, directly or through other shapes. rudof can resolve such a shape on its own, apart from the cycle, so the order is not a problem. A schema like this one:

```turtle
:PersonShape a sh:NodeShape ;
    sh:targetClass :Person ;
    sh:not :RobotShape ;                       # RobotShape is unrelated to the recursion
    sh:property [ sh:path :knows ; sh:node :PersonShape ] .

:RobotShape a sh:NodeShape ;
    sh:property [ sh:path :isRobot ; sh:hasValue true ] .
```

works with `lfp` and `gfp`. rudof evaluates `sh:not :RobotShape` as it does outside a cycle, and resolves the recursive `:knows` property with the selected semantics.

rudof still rejects a negating constraint that points back into a cycle, with every `--recursion-semantics` value. The cycle can be its own or the cycle of another recursive shape. There is no safe order to evaluate it, because the meaning of the negation depends on the result of the cycle.

To see how rudof classifies each shape of a schema, run `rudof shacl -s shapes.ttl -r internal`. The classes are: not recursive, positive recursive, stratified recursive and non-stratified recursive.

## Shape classes
A shape class is a node shape that is also a class.
Its targets are the instances of the class, and the instances of its subclasses.
You declare it with the `sh:ShapeClass` type of SHACL 1.2.
It has the same meaning as the two types `rdfs:Class` and `sh:NodeShape`.

For example, this is `person_class.ttl`:

```turtle
prefix sh:   <http://www.w3.org/ns/shacl#>
prefix :     <http://example.org/>

:Person a sh:ShapeClass ;
  sh:property [ sh:path :name ; sh:minCount 1 ] .
```

The file `students.ttl` has three people:

```turtle
prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>
prefix :     <http://example.org/>

:Student rdfs:subClassOf :Person .

:alice a :Person ; :name "Alice" .
:bob   a :Person .
:carol a :Student .
```

```sh
$ rudof shacl-validate --shapes person_class.ttl students.ttl
╭──────────────┬────────┬────────────────────────────────┬───────┬───────┬────────────────────────────────────┬─────────────────────────────╮
│ Severity     │ Node   │ Component                      │ Path  │ Value │ Source shape                       │ Details                     │
├──────────────┼────────┼────────────────────────────────┼───────┼───────┼────────────────────────────────────┼─────────────────────────────┤
│ sh:Violation │ :bob   │ sh:MinCountConstraintComponent │ :name │       │ _:da9df7d751a360f58f27a531457e052f │ - MinCount(1) not satisfied │
│              │        │                                │       │       │                                    │                             │
├──────────────┼────────┼────────────────────────────────┼───────┼───────┼────────────────────────────────────┼─────────────────────────────┤
│ sh:Violation │ :carol │ sh:MinCountConstraintComponent │ :name │       │ _:da9df7d751a360f58f27a531457e052f │ - MinCount(1) not satisfied │
│              │        │                                │       │       │                                    │                             │
╰──────────────┴────────┴────────────────────────────────┴───────┴───────┴────────────────────────────────────┴─────────────────────────────╯
```

`:bob` is a `:Person`, and `:carol` is a `:Student`, which is a subclass of `:Person`.
Neither of them has a `:name`, so both fail.
rudof reads the `rdfs:subClassOf` triples from the data.

## Computed values
SHACL 1.2 lets a property shape compute value nodes with node expressions.
rudof supports two properties for this:

- `sh:values` adds the output nodes of a node expression to the value nodes of each focus node.
- `sh:defaultValue` gives the value nodes of a focus node when it has no other value nodes.

Both properties need a predicate path.
If the path of the shape is not a single predicate, rudof rejects the shapes graph.

A node expression can be a constant, a `shnex:` expression, a SHACL-SPARQL expression or [a SPARQL function](#sparql-functions-in-node-expressions).
`sh:select` runs a SPARQL `SELECT` query that projects one variable.
`sh:sparqlExpr` computes the value of one SPARQL expression.
In both, `$this` holds the focus node, and `sh:prefixes` gives the prefixes of the query.

For example, this is `computed.ttl`. `:fullName` joins the first and last names, and `:country` is `:Spain` when the data has no country:

```turtle
prefix sh:    <http://www.w3.org/ns/shacl#>
prefix shnex: <http://www.w3.org/ns/shacl-node-expr#>
prefix :      <http://example.org/>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property [
    sh:path :fullName ;
    sh:values [ sh:select """
      SELECT ?full WHERE {
        $this <http://example.org/first> ?f ; <http://example.org/last> ?l .
        BIND (CONCAT(?f, " ", ?l) AS ?full)
      }""" ] ;
    sh:maxLength 10 ;
  ] ;
  sh:property [
    sh:path :country ;
    sh:defaultValue :Spain ;
    sh:in ( :Spain :Portugal ) ;
  ] .
```

The file `names.ttl` has two people:

```turtle
prefix : <http://example.org/>

:alice a :Person ; :first "Alice" ; :last "Smith" .
:bob   a :Person ; :first "Roberto" ; :last "Fernandez" ; :country :France .
```

```sh
$ rudof shacl-validate --shapes computed.ttl names.ttl
╭──────────────┬────────┬─────────────────────────────────┬───────────┬─────────────────────┬────────────────────────────────────┬────────────────────────────────────────────────────────────────────╮
│ Severity     │ Node   │ Component                       │ Path      │ Value               │ Source shape                       │ Details                                                            │
├──────────────┼────────┼─────────────────────────────────┼───────────┼─────────────────────┼────────────────────────────────────┼────────────────────────────────────────────────────────────────────┤
│ sh:Violation │ :alice │ sh:MaxLengthConstraintComponent │ :fullName │ "Alice Smith"       │ _:e47f3c20c10abcc246618cdde0364dbf │ - MaxLength(10) not satisfied                                      │
│              │        │                                 │           │                     │                                    │                                                                    │
├──────────────┼────────┼─────────────────────────────────┼───────────┼─────────────────────┼────────────────────────────────────┼────────────────────────────────────────────────────────────────────┤
│ sh:Violation │ :bob   │ sh:InConstraintComponent        │ :country  │ :France             │ _:f478b2a6189bd69657c28d8bb87cb456 │ - In constraint not satisfied. Expected one of [:Spain, :Portugal] │
│              │        │                                 │           │                     │                                    │                                                                    │
├──────────────┼────────┼─────────────────────────────────┼───────────┼─────────────────────┼────────────────────────────────────┼────────────────────────────────────────────────────────────────────┤
│ sh:Violation │ :bob   │ sh:MaxLengthConstraintComponent │ :fullName │ "Roberto Fernandez" │ _:e47f3c20c10abcc246618cdde0364dbf │ - MaxLength(10) not satisfied                                      │
│              │        │                                 │           │                     │                                    │                                                                    │
╰──────────────┴────────┴─────────────────────────────────┴───────────┴─────────────────────┴────────────────────────────────────┴────────────────────────────────────────────────────────────────────╯
```

`:alice` has no country, so its value node is the default `:Spain`.
`:bob` has the country `:France`, so rudof does not use the default.

> [!NOTE]
> The SPARQL expressions need data that answers SPARQL queries, such as data in memory.
> `$this` can be a blank node only if the data is in memory.

## Use the new constraints of SHACL 1.2

rudof supports SHACL 1.2 Core. It has new constraints about lists, conditions, unique values and other things.
Refer to [SHACL 1.2 Core](../guides/shacl12-core.md) for an example of each one.

## Validate RDF 1.2 data
SHACL shapes can have constraints about triple terms, reifiers and base directions.
For example, `sh:reifierShape` gives the shape of the reifiers of each triple.
Refer to [SHACL for RDF 1.2](../guides/shacl-rdf12.md).

## SPARQL functions in node expressions
A node expression can also call [a function of SPARQL](https://www.w3.org/TR/shacl12-node-expr/#sparql-functions).
The property is the function, in the namespace `http://www.w3.org/ns/sparql#`.
The object is the list of arguments, for example `[ sparql:plus ( 38 4 ) ]`.
If the function has only one argument, you can write it without the list.
Each argument is a node expression.

rudof supports the 77 functions of the specification.
Some of them read RDF 1.2 terms, such as `sparql:subject`, `sparql:predicate`, `sparql:object` and `sparql:langdir`.

### An easy example
Each email must contain `@`. These are the shapes `examples/shacl/email_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>

:PersonShape a sh:NodeShape ;
  sh:targetSubjectsOf :email ;
  sh:property :emailShape .

# Each email contains "@"
:emailShape a sh:PropertyShape ;
  sh:path :email ;
  sh:expression [ sparql:contains ( [ shnex:var "value" ] "@" ) ] .
```

`shnex:var "value"` is the value of the property. The result of the expression must be `true` for each value.
This is the data `examples/shacl/email.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :email "alice@example.org" .

:bob :email "bob.example.org" .
```

```sh
$ rudof shacl-validate --shapes examples/shacl/email_shapes.ttl examples/shacl/email.ttl -r compact
╭──────────────┬──────┬──────────────────────────────────┬────────┬───────────────────┬──────────────╮
│ Severity     │ Node │ Component                        │ Path   │ Value             │ Source shape │
├──────────────┼──────┼──────────────────────────────────┼────────┼───────────────────┼──────────────┤
│ sh:Violation │ :bob │ sh:ExpressionConstraintComponent │ :email │ "bob.example.org" │ :emailShape  │
╰──────────────┴──────┴──────────────────────────────────┴────────┴───────────────────┴──────────────╯
```

The email of Bob does not contain `@`.

### An example with RDF 1.2 terms
These are the shapes `examples/shacl/sparql_functions.ttl`:

```turtle
prefix :       <http://example.org/>
prefix rdf:    <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
prefix sh:     <http://www.w3.org/ns/shacl#>
prefix shnex:  <http://www.w3.org/ns/shacl-node-expr#>
prefix sparql: <http://www.w3.org/ns/sparql#>

# The reified triple must have the property :knows
:Statement a sh:NodeShape ;
  sh:targetSubjectsOf rdf:reifies ;
  sh:property :reifies .

:reifies a sh:PropertyShape ;
  sh:path rdf:reifies ;
  sh:nodeKind sh:TripleTerm ;
  sh:expression [
    sparql:sameTerm ( [ sparql:predicate [ shnex:var "value" ] ] :knows )
  ] .

# The end is not before the start, if both exist
:Period a sh:NodeShape ;
  sh:targetSubjectsOf :start ;
  sh:expression [
    sparql:coalesce (
      [ sparql:less-than-or-equal ( [ shnex:pathValues :start ] [ shnex:pathValues :end ] ) ]
      true
    )
  ] .
```

This is the data `examples/shacl/sparql_functions_data.ttl`:

```turtle
prefix : <http://example.org/>

:alice :knows :bob ~ :r1 {| :start 2001 ; :end 2010 |} .
:alice :likes :dave ~ :r2 {| :start 2015 ; :end 2012 |} .
:bob :knows :carol ~ :r3 {| :start 2020 |} .
```

```sh
$ rudof shacl-validate --shapes examples/shacl/sparql_functions.ttl examples/shacl/sparql_functions_data.ttl -r compact
╭──────────────┬──────┬──────────────────────────────────┬─────────────┬─────────────────────────┬──────────────╮
│ Severity     │ Node │ Component                        │ Path        │ Value                   │ Source shape │
├──────────────┼──────┼──────────────────────────────────┼─────────────┼─────────────────────────┼──────────────┤
│ sh:Violation │ :r2  │ sh:ExpressionConstraintComponent │             │ :r2                     │ :Period      │
├──────────────┼──────┼──────────────────────────────────┼─────────────┼─────────────────────────┼──────────────┤
│ sh:Violation │ :r2  │ sh:ExpressionConstraintComponent │ rdf:reifies │ <<:alice :likes :dave>> │ :reifies     │
╰──────────────┴──────┴──────────────────────────────────┴─────────────┴─────────────────────────┴──────────────╯
```

`:r2` has two errors.
The property of its triple is `:likes`, and its end is before its start.
`:r3` has no end, so `sparql:less-than-or-equal` has no value, and `sparql:coalesce` gives `true`.

An argument without a value is unbound, as in SPARQL.
Then the expression has no value, except for `sparql:bound`, `sparql:coalesce`, `sparql:if`, `sparql:logical-and` and `sparql:logical-or`.
If a function has an error, such as `[ sparql:divide ( 1 0 ) ]`, the validation stops with an error.

> [!NOTE]
> Most functions run a SPARQL query, so they need data that answers SPARQL queries.
> The functions about terms, the logical functions and the comparisons of integers work with any data.

## Custom functions in node expressions
A shapes graph can declare new functions for its node expressions.
A function has a body in `sh:bodyExpression`.
The body is a node expression that reads the arguments with `shnex:arg`.
SHACL 1.2 has two types of functions:

- [A list parameter function](https://www.w3.org/TR/shacl12-node-expr/#custom-list-parameter-functions) has a list of arguments, for example `[ :fullName ( "Alice" "Cooper" ) ]`. Each argument is one node. `[ shnex:arg 0 ]` is the first argument.
- [A named parameter function](https://www.w3.org/TR/shacl12-node-expr/#custom-named-parameter-functions) has a property for each argument, for example `[ :average ( 25 45 ) ]`. An argument can have many nodes. `[ shnex:arg :average ]` is the argument of the property `:average`.

These are the shapes `examples/shacl/custom_functions.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>

# Joins two strings with a space
:fullName a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sparql:concat ( [ shnex:arg 0 ] " " [ shnex:arg 1 ] ) ] .

# The average of some numbers
:Average a sh:NamedParameterExpressionFunction ;
  sh:parameter [ sh:path :average ; sh:keyParameter true ] ;
  sh:bodyExpression [
    sparql:divide (
      [ shnex:sum [ shnex:arg :average ] ]
      [ shnex:count [ shnex:arg :average ] ]
    )
  ] .

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :nameShape .

# The name is the first name and the last name
:nameShape a sh:PropertyShape ;
  sh:path :name ;
  sh:expression [
    sparql:equals (
      [ shnex:var "value" ]
      [ :fullName ( [ shnex:pathValues :firstName ] [ shnex:pathValues :lastName ] ) ]
    )
  ] .

# The average age of the employees is at least 30
:CompanyShape a sh:NodeShape ;
  sh:targetClass :Company ;
  sh:expression [
    sparql:greater-than-or-equal (
      [ :average [ shnex:pathValues ( :employee :age ) ] ]
      30
    )
  ] .
```

A named parameter function needs a key parameter. It has `sh:keyParameter true`, and it identifies the function in an expression.
This is the data `examples/shacl/custom_functions_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :name "Alice Cooper" ; :firstName "Alice" ; :lastName "Cooper" ; :age 25 .
:bob a :Person ; :name "Bob" ; :firstName "Bob" ; :lastName "Smith" ; :age 45 .

:acme a :Company ; :employee :alice , :bob .
:initech a :Company ; :employee :alice .
```

```sh
$ rudof shacl-validate --shapes examples/shacl/custom_functions.ttl examples/shacl/custom_functions_data.ttl -r compact
╭──────────────┬──────────┬──────────────────────────────────┬───────┬──────────┬───────────────╮
│ Severity     │ Node     │ Component                        │ Path  │ Value    │ Source shape  │
├──────────────┼──────────┼──────────────────────────────────┼───────┼──────────┼───────────────┤
│ sh:Violation │ :bob     │ sh:ExpressionConstraintComponent │ :name │ "Bob"    │ :nameShape    │
├──────────────┼──────────┼──────────────────────────────────┼───────┼──────────┼───────────────┤
│ sh:Violation │ :initech │ sh:ExpressionConstraintComponent │       │ :initech │ :CompanyShape │
╰──────────────┴──────────┴──────────────────────────────────┴───────┴──────────┴───────────────╯
```

The name of Bob does not have the last name.
The only employee of `:initech` is 25 years old, so the average is less than 30.

A function can call other functions, and it can also call itself.
rudof stops with an error if there are more than 64 calls inside other calls.
A SPARQL query can also call the list parameter functions. See [Custom functions in SPARQL queries](#custom-functions-in-sparql-queries).

## SPARQL constraints
A shape can have a constraint in SPARQL, with [`sh:sparql`](https://www.w3.org/TR/shacl12-sparql/#sparql-constraints).
The constraint has a `SELECT` query in `sh:select`.
`rudof` runs the query for each focus node, and `$this` is the focus node.
Each solution of the query is a violation. The variable `?value` gives the value of the result.

These are the shapes `examples/shacl/sparql_constraint.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

<http://example.org/> sh:declare [
    sh:prefix "" ;
    sh:namespace "http://example.org/"^^xsd:anyURI
  ] .

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:sparql [
    sh:message "{$this} knows itself" ;
    sh:prefixes <http://example.org/> ;
    sh:select "SELECT $this WHERE { $this :knows $this }"
  ] , [
    sh:severity sh:Warning ;
    sh:message "{$this} knows {?value}, but {?value} does not know {$this}" ;
    sh:prefixes <http://example.org/> ;
    sh:select """SELECT $this ?value WHERE {
      $this :knows ?value .
      FILTER NOT EXISTS { ?value :knows $this }
    }"""
  ] .
```

This is the data `examples/shacl/sparql_constraint_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :knows :bob .
:bob a :Person ; :knows :alice , :carol .
:carol a :Person ; :knows :carol .
```

```sh
$ rudof shacl-validate --shapes examples/shacl/sparql_constraint.ttl examples/shacl/sparql_constraint_data.ttl
╭──────────────┬────────┬──────────────────────────────┬──────┬────────┬──────────────┬──────────────────────────────────────────────────────────────────────────────────╮
│ Severity     │ Node   │ Component                    │ Path │ Value  │ Source shape │ Details                                                                          │
├──────────────┼────────┼──────────────────────────────┼──────┼────────┼──────────────┼──────────────────────────────────────────────────────────────────────────────────┤
│ sh:Violation │ :carol │ sh:SPARQLConstraintComponent │      │ :carol │ :PersonShape │ - http://example.org/carol knows itself                                          │
│              │        │                              │      │        │              │                                                                                  │
├──────────────┼────────┼──────────────────────────────┼──────┼────────┼──────────────┼──────────────────────────────────────────────────────────────────────────────────┤
│ sh:Warning   │ :bob   │ sh:SPARQLConstraintComponent │      │ :carol │ :PersonShape │ - http://example.org/bob knows http://example.org/carol, but http://example.org/ │
│              │        │                              │      │        │              │ carol does not know http://example.org/bob                                       │
│              │        │                              │      │        │              │                                                                                  │
╰──────────────┴────────┴──────────────────────────────┴──────┴────────┴──────────────┴──────────────────────────────────────────────────────────────────────────────────╯
```

Each constraint can have its own `sh:severity` and `sh:message`.
The first constraint has no `sh:severity`, so its results have the severity of the shape. The default is `sh:Violation`.
The results of the second constraint are warnings.

### Prefixes
The prefixes at the start of the Turtle file do not apply to the queries.
A graph declares the prefixes of its queries with `sh:declare`.
A query selects them in one of these ways:

- With `sh:prefixes`, it uses the declarations of that graph and of the graphs in its `owl:imports`. The name of a graph can also be its `owl:versionIRI`.
- Without `sh:prefixes`, it uses the declarations of all the instances of `owl:Ontology`, `sh:ShapesGraph`, `sh:RulesGraph` and `sh:DataGraph`.

For example, with this declaration, the queries do not need `sh:prefixes`:

```turtle
<http://example.org/> a sh:ShapesGraph ;
  sh:declare [
    sh:prefix "" ;
    sh:namespace "http://example.org/"^^xsd:anyURI
  ] .
```

A query can also have its own `PREFIX` lines, which have priority.
These rules also apply to constraint components, node expressions and inference rules.

### Custom functions in SPARQL queries
A SPARQL query can call the [list parameter functions](#custom-functions-in-node-expressions) that the shapes graph declares.
The [SPARQL functions](https://www.w3.org/TR/shacl12-sparql/#sparql-functions) of SHACL 1.2 work in this way.

These are the shapes `examples/shacl/sparql_custom_functions.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

<http://example.org/> sh:declare [
    sh:prefix "" ;
    sh:namespace "http://example.org/"^^xsd:anyURI
  ] .

# The number of employees of a company, with an optional minimum age
:employees a sh:ListParameterExpressionFunction ;
  sh:parameter [ sh:path shnex:arg0 ; sh:name "company" ] ;
  sh:parameter [ sh:path shnex:arg1 ; sh:name "minimum age" ; sh:optional true ] ;
  sh:bodyExpression [
    sh:prefixes <http://example.org/> ;
    sh:select """SELECT (COUNT(?employee) AS ?result) WHERE {
      $arg0 :employee ?employee .
      ?employee :age ?age .
      FILTER (?age >= COALESCE($arg1, 0))
    }"""
  ] .

# Half of a number
:half a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sparql:divide ( [ shnex:arg 0 ] 2 ) ] .

# Half of the employees of a company, or more, are at least 40 years old
:CompanyShape a sh:NodeShape ;
  sh:targetClass :Company ;
  sh:sparql [
    sh:message "Number of employees who are 40 or older: {?value}" ;
    sh:prefixes <http://example.org/> ;
    sh:select """SELECT $this ?value WHERE {
      BIND (:employees($this, 40) AS ?value)
      FILTER (?value < :half(:employees($this)))
    }"""
  ] .
```

In the body of a function, `$arg0` is the first argument of `sh:select` and `sh:sparqlExpr`, `$arg1` is the second one, and so on.
A parameter with `sh:optional true` can have no value.
This is the data `examples/shacl/sparql_custom_functions_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice :age 25 .
:bob :age 45 .
:carol :age 31 .

:acme a :Company ; :employee :alice , :bob .
:initech a :Company ; :employee :alice , :bob , :carol .
```

```sh
$ rudof shacl-validate --shapes examples/shacl/sparql_custom_functions.ttl examples/shacl/sparql_custom_functions_data.ttl
╭──────────────┬──────────┬──────────────────────────────┬──────┬──────────────────┬───────────────┬──────────────────────────────────────────────╮
│ Severity     │ Node     │ Component                    │ Path │ Value            │ Source shape  │ Details                                      │
├──────────────┼──────────┼──────────────────────────────┼──────┼──────────────────┼───────────────┼──────────────────────────────────────────────┤
│ sh:Violation │ :initech │ sh:SPARQLConstraintComponent │      │ "1"^^xsd:integer │ :CompanyShape │ - Number of employees who are 40 or older: 1 │
│              │          │                              │      │                  │               │                                              │
╰──────────────┴──────────┴──────────────────────────────┴──────┴──────────────────┴───────────────┴──────────────────────────────────────────────╯
```

Only one of the three employees of `:initech` is 40 or older.

A call to a function is an error of SPARQL in these cases:

- The function returns no nodes, or more than one node.
- An argument has an error or has no value, and its parameter is not optional.
- An argument is a blank node.
- The body has an error.
- There are more than 64 calls inside other calls, or a call makes more than 100000 other calls.

An error of SPARQL does not stop the validation. In a `BIND`, the variable has no value. In a `FILTER`, there is no solution.

All the queries of the shapes graph can call these functions, for example the [validators of a constraint component](#custom-constraint-components) and the [SPARQL rules](#inference-rules-before-validation).
The functions need data in memory. They do not work with a SPARQL endpoint, and `rudof` returns an error.
A function cannot replace a function of SPARQL, such as `xsd:integer`.

## Custom constraint components
A shapes graph can declare new constraints with SPARQL.
A [constraint component](https://www.w3.org/TR/shacl12-sparql/#sparql-constraint-components) has parameters and validators.
A shape uses the component when it has a value for each mandatory parameter.

These are the shapes `examples/shacl/custom_constraints.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

<http://example.org/> sh:declare [
    sh:prefix "" ;
    sh:namespace "http://example.org/"^^xsd:anyURI
  ] .

# The length of a text, with an optional minimum
:LengthComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path :maxChars ] ;
  sh:parameter [ sh:path :minChars ; sh:optional true ] ;
  sh:validator [
    sh:message "{$value} must have {$maxChars} characters or fewer" ;
    sh:ask """ASK {
      BIND (strlen(str($value)) AS ?length)
      FILTER (?length <= $maxChars && (!bound($minChars) || ?length >= $minChars))
    }"""
  ] .

# The values of a property are not older than the focus node
:NotOlderComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path :notOlderBy ] ;
  sh:propertyValidator [
    sh:message "{?value} is {?years} years older than {$this}" ;
    sh:prefixes <http://example.org/> ;
    sh:select """SELECT $this ?value ?years WHERE {
      $this :age ?age ; $PATH ?value .
      ?value :age ?otherAge .
      BIND (?otherAge - ?age AS ?years)
      FILTER (?years > $notOlderBy)
    }"""
  ] .

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :nameShape , :knowsShape .

:nameShape a sh:PropertyShape ;
  sh:path :name ;
  :minChars 2 ;
  :maxChars 10 .

:knowsShape a sh:PropertyShape ;
  sh:path :knows ;
  :notOlderBy 15 .
```

This is the data `examples/shacl/custom_constraints_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :name "Alice" ; :age 25 ; :knows :bob .
:bob a :Person ; :name "Bob" ; :age 45 ; :knows :alice .
:carol a :Person ; :name "Carol Smith Cooper" ; :age 40 ; :knows :bob .
```

```sh
$ rudof shacl-validate --shapes examples/shacl/custom_constraints.ttl examples/shacl/custom_constraints_data.ttl -r details
╭──────────────┬────────┬────────────────────┬────────┬──────────────────────┬──────────────┬──────────────────────────────────────────────────────────────────────────╮
│ Severity     │ Node   │ Component          │ Path   │ Value                │ Source shape │ Details                                                                  │
├──────────────┼────────┼────────────────────┼────────┼──────────────────────┼──────────────┼──────────────────────────────────────────────────────────────────────────┤
│ sh:Violation │ :alice │ :NotOlderComponent │ :knows │ :bob                 │ :knowsShape  │ - http://example.org/bob is 20 years older than http://example.org/alice │
│              │        │                    │        │                      │              │                                                                          │
├──────────────┼────────┼────────────────────┼────────┼──────────────────────┼──────────────┼──────────────────────────────────────────────────────────────────────────┤
│ sh:Violation │ :carol │ :LengthComponent   │ :name  │ "Carol Smith Cooper" │ :nameShape   │ - Carol Smith Cooper must have 10 characters or fewer                    │
│              │        │                    │        │                      │              │                                                                          │
╰──────────────┴────────┴────────────────────┴────────┴──────────────────────┴──────────────┴──────────────────────────────────────────────────────────────────────────╯
```

The name of Carol has 18 characters.
Alice knows Bob, who is 20 years older.

### Parameters
Each parameter has a property in `sh:path`.
The last part of the IRI is the name of the variable in the queries, so `:maxChars` is `$maxChars`.
A parameter with `sh:optional true` can have no value.

If a component has one parameter, each value is a different constraint.
If a component has more parameters, a shape has at most one value for each.

### Validators
The type of the shape selects the validator:

| Property | Query | Used in |
| --- | --- | --- |
| `sh:nodeValidator` | `sh:select` | Node shapes |
| `sh:propertyValidator` | `sh:select` | Property shapes |
| `sh:validator` | `sh:ask` | Shapes without one of the other two validators |

- A `SELECT` query returns the errors. It reads the focus node in `$this`. In a property shape, `$PATH` is the path of the shape.
- An `ASK` query runs for each value node. It reads the value in `$value`. It returns `false` if the value does not conform.

If a component has no validator for a shape, `rudof` ignores the constraint.

### Messages
`rudof` uses the first message that it finds in this list:

1. The variable `?message` of a `SELECT` query
2. The `sh:message` of the validator
3. The `sh:message` of the component
4. The `sh:message` of the shape

A message can contain variables and parameters, such as `{$value}` or `{?maxChars}`.

## Queries to other endpoints
The SPARQL queries of a shapes graph can use `SERVICE` to get data from another SPARQL endpoint.
This applies to constraints, constraint components, node expressions and rules.

These are the shapes `examples/shacl/service_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

# The country of a person must exist in Wikidata
:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:sparql [
    sh:message "{?value} is not a country of Wikidata" ;
    sh:select """SELECT $this ?value WHERE {
      $this <http://example.org/country> ?value .
      FILTER NOT EXISTS {
        SERVICE <https://query.wikidata.org/sparql> {
          ?value <http://www.wikidata.org/prop/direct/P31> <http://www.wikidata.org/entity/Q6256>
        }
      }
    }"""
  ] .
```

This is the data `examples/shacl/service_data.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX wd: <http://www.wikidata.org/entity/>

:alice a :Person ; :country wd:Q29 .
:bob a :Person ; :country wd:Q42 .
```

Italy (`wd:Q29`) is a country of Wikidata. The writer Douglas Adams (`wd:Q42`) is not a country.

```sh
$ rudof shacl-validate --shapes examples/shacl/service_shapes.ttl examples/shacl/service_data.ttl -r compact
╭──────────────┬──────┬──────────────────────────────┬──────┬────────┬──────────────╮
│ Severity     │ Node │ Component                    │ Path │ Value  │ Source shape │
├──────────────┼──────┼──────────────────────────────┼──────┼────────┼──────────────┤
│ sh:Violation │ :bob │ sh:SPARQLConstraintComponent │      │ wd:Q42 │ :PersonShape │
╰──────────────┴──────┴──────────────────────────────┴──────┴────────┴──────────────╯
```

With `SERVICE`, a shapes graph can send requests and data to other computers.
SHACL 1.2 recommends that shapes do not use `SERVICE`, and it lets a processor reject it.
Use `--allow-service false` to reject these shapes, for example if you do not know their author:

```sh
$ rudof shacl-validate --shapes examples/shacl/service_shapes.ttl examples/shacl/service_data.ttl --allow-service false
Error: SHACL error: SHACL validation failed: A SPARQL query of the shapes graph has SERVICE, and the option allow_service is false: SELECT $this ?value WHERE {
      $this <http://example.org/country> ?value .
      FILTER NOT EXISTS {
        SERVICE <https://query.wikidata.org/sparql> {
          ?value <http://www.wikidata.org/prop/direct/P31> <http://www.wikidata.org/entity/Q6256>
        }
      }
    }
```

The error shows the first query with `SERVICE`. `rudof` does not run any query of the shapes graph.

To reject `SERVICE` in all the validations and in [`rudof infer`](./infer.md), set the key in `rudof.toml`:

```toml
[shacl]
allow_service = false
```

The option `--allow-service` has priority over this key. The key does not change [`rudof query`](./query.md).

## Inference rules before validation

A shapes graph can have [SHACL 1.2 inference rules](https://www.w3.org/TR/shacl12-rules/). If it has `sh:entailment sh:RulesEntailment`, `rudof` runs its rules before the validation. The validation then sees the inferred triples too.

The file `rectangles.ttl` has this data:

```turtle
prefix : <http://example.org/>

:r1 a :Rectangle ; :width 2 ; :height 3 .
:r2 a :Rectangle ; :width 4 ; :height 4 .
```

In `square_shapes.ttl`, a rule types the rectangles with the same width and height as squares. The width of a square must be at most 3.

```turtle
prefix :    <http://example.org/>
prefix sh:  <http://www.w3.org/ns/shacl#>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

: sh:entailment sh:RulesEntailment .

:RectangleShape a sh:NodeShape ;
  sh:targetClass :Rectangle ;
  sh:rule [
    a sh:TripleRule ;
    sh:condition [ sh:property [ sh:path :width ; sh:equals :height ] ] ;
    sh:predicate rdf:type ;
    sh:object :Square
  ] .

:SquareShape a sh:NodeShape ;
  sh:targetClass :Square ;
  sh:property :SquareWidth .

:SquareWidth sh:path :width ;
  sh:maxInclusive 3 .
```

The rule types `:r2` as a square, so `:r2` must conform to `:SquareShape`:

```sh
rudof shacl-validate -s square_shapes.ttl -r compact rectangles.ttl
╭──────────────┬──────┬────────────────────────────────────┬────────┬──────────────────┬──────────────╮
│ Severity     │ Node │ Component                          │ Path   │ Value            │ Source shape │
├──────────────┼──────┼────────────────────────────────────┼────────┼──────────────────┼──────────────┤
│ sh:Violation │ :r2  │ sh:MaxInclusiveConstraintComponent │ :width │ "4"^^xsd:integer │ :SquareWidth │
╰──────────────┴──────┴────────────────────────────────────┴────────┴──────────────────┴──────────────╯
```

`rudof` cannot add the inferred triples to a SPARQL endpoint, so the validation of data from an endpoint with these rules fails. [`rudof infer`](./infer.md) writes the triples that the rules infer.

## Validating against a SPARQL endpoint

With an endpoint, rudof reads only the data that the validation needs, through a cache, so that it sends no lookup twice. For data in memory, rudof first builds an index by class. Over an endpoint, that index needs every triple, so rudof skips it. `--fetch-strategy` selects how rudof fetches the data:

- `on-demand` (the default) fetches the data of each focus node when the validation needs
  it: about one request per focus node and path. Use it to validate a few nodes.
- `by-shape` fetches the data shape by shape before the validation starts. It follows the approach of Corman, Florenzano, Reutter and Savković, [*Validating SHACL constraints over a SPARQL endpoint*](https://jreutter.ing.uc.cl/SHACL_19.pdf) (ISWC 2019). rudof starts from the shapes with targets, and continues with the shapes that they reference, breadth first. For each shape, one query fetches the data of up to 50 nodes. So the number of queries depends on the shapes, not on the number of nodes. Use it to validate many nodes.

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
- rudof validates the fetched data in memory with its own engine, instead of the rule saturation of the paper. It uses the same semantics for recursive shapes (see `--recursion-semantics`), supports every constraint component, and gives the full report. If the validation needs data that the prefetch did not get, rudof fetches it on demand, so the result does not change. For example, data deeper than `prefetch_max_rounds` shape references, or data that a SPARQL-based constraint reads.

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
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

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
          [possible values: internal, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, json, plantuml, svg, png, html]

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

      --allow-service <BOOL>
          Whether the SPARQL queries of the shapes can have SERVICE (default: true). With `false`, shapes with SERVICE are an error and no query runs

          [possible values: true, false]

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
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --valid <FILE>
          Write the valid subgraph to FILE: the triples that the validation reads for the conformant focus node/shape pairs

      --valid-format <FORMAT>
          RDF format of the --valid file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --invalid <FILE>
          Write the invalid subgraph to FILE: the triples that the validation reads and that are not valid

      --invalid-format <FORMAT>
          RDF format of the --invalid file

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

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

      --html-extract <MODE>
          RDF to read from HTML data: microdata, rdfa, jsonld or any (default: the config, else any)

          [possible values: microdata, rdfa, jsonld, any]

  -h, --help
          Print help (see a summary with '-h')
```

## See also

- [RDF backends](../guides/backends.md): where the data is (memory, QLever or a SPARQL endpoint).

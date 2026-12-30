# SHACL 1.2 Core

[SHACL 1.2 Core](https://www.w3.org/TR/shacl12-core/) adds new constraints and new targets to SHACL. This page has a small example of each one. [SHACL for RDF 1.2](./shacl-rdf12.md) describes the shapes for reifiers and triple terms.

The files are in [`examples/shacl12`](https://github.com/rudof-project/rudof/tree/master/examples/shacl12). Run the commands from the root folder of the repository. The order of the rows in the results can change between runs.

## Alternatives in a list

`sh:class`, `sh:datatype` and `sh:nodeKind` accept a list. The value must match one member of the list. In SHACL 1.0, the same shape needs `sh:or`.

These are the shapes `examples/shacl12/alternatives_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :birthDateShape , :worksForShape .

:birthDateShape a sh:PropertyShape ;
  sh:path :birthDate ;
  sh:datatype ( xsd:date xsd:gYear ) .

:worksForShape a sh:PropertyShape ;
  sh:path :worksFor ;
  sh:class ( :Company :University ) .
```

This is the data `examples/shacl12/alternatives_data.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:alice a :Person ; :birthDate "1980"^^xsd:gYear ; :worksFor :acme .
:bob   a :Person ; :birthDate 1980 ; :worksFor :alice .
:acme  a :Company .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/alternatives_shapes.ttl examples/shacl12/alternatives_data.ttl -r compact
╭──────────────┬──────┬────────────────────────────────┬────────────┬─────────────────────┬─────────────────╮
│ Severity     │ Node │ Component                      │ Path       │ Value               │ Source shape    │
├──────────────┼──────┼────────────────────────────────┼────────────┼─────────────────────┼─────────────────┤
│ sh:Violation │ :bob │ sh:ClassConstraintComponent    │ :worksFor  │ :alice              │ :worksForShape  │
├──────────────┼──────┼────────────────────────────────┼────────────┼─────────────────────┼─────────────────┤
│ sh:Violation │ :bob │ sh:DatatypeConstraintComponent │ :birthDate │ "1980"^^xsd:integer │ :birthDateShape │
╰──────────────┴──────┴────────────────────────────────┴────────────┴─────────────────────┴─────────────────╯
```

The year of Alice is valid. The value `1980` of Bob is an integer, and `:alice` is not a company or a university.

`sh:rootClass` also accepts a class or a list. The value is one of these classes, or a subclass of one of them.

## Lists as values

A value can be an RDF list. These constraints check the list:

| Constraint | The value is a list… |
| --- | --- |
| `sh:minListLength`, `sh:maxListLength` | with this number of members |
| `sh:uniqueMembers` | without repeated members |
| `sh:memberShape` | with members that conform to the shape |

These are the shapes `examples/shacl12/lists_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:CourseShape a sh:NodeShape ;
  sh:targetClass :Course ;
  sh:property :speakersShape .

:speakersShape a sh:PropertyShape ;
  sh:path :speakers ;
  sh:minListLength 1 ;
  sh:uniqueMembers true ;
  sh:memberShape [ sh:class :Person ] .
```

This is the data `examples/shacl12/lists_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:algebra a :Course ; :speakers ( :alice :bob ) .
:logic   a :Course ; :speakers ( :alice :alice ) .
:physics a :Course ; :speakers () .
:music   a :Course ; :speakers ( :alice "Bob" ) .

:alice a :Person .
:bob   a :Person .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/lists_shapes.ttl examples/shacl12/lists_data.ttl -r compact
╭──────────────┬──────────┬─────────────────────────────────────┬───────────┬──────────────────────────────────────────────────┬────────────────╮
│ Severity     │ Node     │ Component                           │ Path      │ Value                                            │ Source shape   │
├──────────────┼──────────┼─────────────────────────────────────┼───────────┼──────────────────────────────────────────────────┼────────────────┤
│ sh:Violation │ :music   │ sh:MemberShapeConstraintComponent   │ :speakers │ _:…                                              │ :speakersShape │
├──────────────┼──────────┼─────────────────────────────────────┼───────────┼──────────────────────────────────────────────────┼────────────────┤
│ sh:Violation │ :physics │ sh:MinListLengthConstraintComponent │ :speakers │ <http://www.w3.org/1999/02/22-rdf-syntax-ns#nil> │ :speakersShape │
├──────────────┼──────────┼─────────────────────────────────────┼───────────┼──────────────────────────────────────────────────┼────────────────┤
│ sh:Violation │ :logic   │ sh:UniqueMembersConstraintComponent │ :speakers │ _:…                                              │ :speakersShape │
╰──────────────┴──────────┴─────────────────────────────────────┴───────────┴──────────────────────────────────────────────────┴────────────────╯
```

The course `:logic` has the same speaker two times, `:physics` has no speakers, and `"Bob"` is not a person.

## At least one value

`sh:someValue` has a shape. At least one value must conform to it. The other values can be different.

These are the shapes `examples/shacl12/some_value_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :emailShape .

:emailShape a sh:PropertyShape ;
  sh:path :email ;
  sh:someValue [ sh:pattern "@example.org$" ] .
```

This is the data `examples/shacl12/some_value_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :email "alice@example.org" , "alice@home.example" .
:bob   a :Person ; :email "bob@home.example" .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/some_value_shapes.ttl examples/shacl12/some_value_data.ttl -r compact
╭──────────────┬──────┬─────────────────────────────────┬────────┬───────┬──────────────╮
│ Severity     │ Node │ Component                       │ Path   │ Value │ Source shape │
├──────────────┼──────┼─────────────────────────────────┼────────┼───────┼──────────────┤
│ sh:Violation │ :bob │ sh:SomeValueConstraintComponent │ :email │       │ :emailShape  │
╰──────────────┴──────┴─────────────────────────────────┴────────┴───────┴──────────────╯
```

Alice has one email of `example.org`. Bob has none.

## Values that identify a node

`sh:uniqueValuesFor` has a property or a list of properties. Two targets of the shape cannot have the same values for them.

These are the shapes `examples/shacl12/unique_values_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:uniqueValuesFor :email .
```

This is the data `examples/shacl12/unique_values_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :email "alice@example.org" .
:bob   a :Person ; :email "info@example.org" .
:carol a :Person ; :email "info@example.org" .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/unique_values_shapes.ttl examples/shacl12/unique_values_data.ttl -r compact
╭──────────────┬────────┬───────────────────────────────────────┬──────┬───────┬──────────────╮
│ Severity     │ Node   │ Component                             │ Path │ Value │ Source shape │
├──────────────┼────────┼───────────────────────────────────────┼──────┼───────┼──────────────┤
│ sh:Violation │ :bob   │ sh:UniqueValuesForConstraintComponent │      │       │ :PersonShape │
├──────────────┼────────┼───────────────────────────────────────┼──────┼───────┼──────────────┤
│ sh:Violation │ :carol │ sh:UniqueValuesForConstraintComponent │      │       │ :PersonShape │
╰──────────────┴────────┴───────────────────────────────────────┴──────┴───────┴──────────────╯
```

Bob and Carol have the same email, so each one has an error.

## Text in one line

`sh:singleLine true` does not accept line breaks in a value.

These are the shapes `examples/shacl12/single_line_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :nameShape .

:nameShape a sh:PropertyShape ;
  sh:path :name ;
  sh:singleLine true .
```

This is the data `examples/shacl12/single_line_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :name "Alice" .
:bob   a :Person ; :name "Bob\nSmith" .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/single_line_shapes.ttl examples/shacl12/single_line_data.ttl -r compact
╭──────────────┬──────┬──────────────────────────────────┬───────┬────────┬──────────────╮
│ Severity     │ Node │ Component                        │ Path  │ Value  │ Source shape │
├──────────────┼──────┼──────────────────────────────────┼───────┼────────┼──────────────┤
│ sh:Violation │ :bob │ sh:SingleLineConstraintComponent │ :name │ "Bob   │ :nameShape   │
│              │      │                                  │       │ Smith" │              │
╰──────────────┴──────┴──────────────────────────────────┴───────┴────────┴──────────────╯
```

## Compare with the values of a path

`sh:equals`, `sh:disjoint`, `sh:lessThan` and `sh:lessThanOrEquals` accept a property path. In this example, the parents of a person are born before the person. Also, a person and a parent do not know the same people.

These are the shapes `examples/shacl12/paths_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :birthDateShape , :knowsShape .

:birthDateShape a sh:PropertyShape ;
  sh:path ( :parent :birthDate ) ;
  sh:lessThan :birthDate .

:knowsShape a sh:PropertyShape ;
  sh:path :knows ;
  sh:disjoint ( :parent :knows ) .
```

This is the data `examples/shacl12/paths_data.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:alice a :Person ; :birthDate "1950-03-10"^^xsd:date ; :knows :dave .
:bob   a :Person ; :birthDate "1980-05-02"^^xsd:date ; :parent :alice ; :knows :carol .
:carol a :Person ; :birthDate "1985-07-21"^^xsd:date ; :parent :alice ; :knows :dave .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/paths_shapes.ttl examples/shacl12/paths_data.ttl -r compact
╭──────────────┬────────┬────────────────────────────────┬────────┬───────┬──────────────╮
│ Severity     │ Node   │ Component                      │ Path   │ Value │ Source shape │
├──────────────┼────────┼────────────────────────────────┼────────┼───────┼──────────────┤
│ sh:Violation │ :carol │ sh:DisjointConstraintComponent │ :knows │ :dave │ :knowsShape  │
╰──────────────┴────────┴────────────────────────────────┴────────┴───────┴──────────────╯
```

Carol knows Dave. Alice, a parent of Carol, also knows Dave.

## Closed shapes that use the types

`sh:closed sh:ByTypes` allows the properties of all the types of the node. It also allows the properties of their superclasses. A subclass can add properties, and the shape of its superclass can stay closed.

The hierarchy of the classes is in the shapes graph.

These are the shapes `examples/shacl12/by_types_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:Person a rdfs:Class , sh:NodeShape ;
  sh:closed sh:ByTypes ;
  sh:ignoredProperties ( rdf:type ) ;
  sh:property :nameShape .

:nameShape a sh:PropertyShape ;
  sh:path :name .

:Student a rdfs:Class , sh:NodeShape ;
  rdfs:subClassOf :Person ;
  sh:property :studentIdShape .

:studentIdShape a sh:PropertyShape ;
  sh:path :studentId .
```

This is the data `examples/shacl12/by_types_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Student ; :name "Alice" ; :studentId 23 .
:bob   a :Person ;  :name "Bob" ;   :studentId 45 .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/by_types_shapes.ttl examples/shacl12/by_types_data.ttl -r compact
╭──────────────┬──────┬──────────────────────────────┬────────────┬───────────────────┬──────────────╮
│ Severity     │ Node │ Component                    │ Path       │ Value             │ Source shape │
├──────────────┼──────┼──────────────────────────────┼────────────┼───────────────────┼──────────────┤
│ sh:Violation │ :bob │ sh:ClosedConstraintComponent │ :studentId │ "45"^^xsd:integer │ :Person      │
╰──────────────┴──────┴──────────────────────────────┴────────────┴───────────────────┴──────────────╯
```

Alice is a student, so the property `:studentId` is valid. Bob is only a person.

## Shapes with a condition

A shape with `sh:condition` applies only to some of its targets. The other targets have no errors for this shape. In this example, only adults need an email.

These are the shapes `examples/shacl12/condition_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:AdultShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:condition :isAdult ;
  sh:property :emailShape .

:isAdult a sh:PropertyShape ;
  sh:path :age ;
  sh:minCount 1 ;
  sh:minInclusive 18 .

:emailShape a sh:PropertyShape ;
  sh:path :email ;
  sh:minCount 1 .
```

This is the data `examples/shacl12/condition_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :age 35 ; :email "alice@example.org" .
:bob   a :Person ; :age 42 .
:carol a :Person ; :age 11 .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/condition_shapes.ttl examples/shacl12/condition_data.ttl -r compact
╭──────────────┬──────┬────────────────────────────────┬────────┬───────┬──────────────╮
│ Severity     │ Node │ Component                      │ Path   │ Value │ Source shape │
├──────────────┼──────┼────────────────────────────────┼────────┼───────┼──────────────┤
│ sh:Violation │ :bob │ sh:MinCountConstraintComponent │ :email │       │ :emailShape  │
╰──────────────┴──────┴────────────────────────────────┴────────┴───────┴──────────────╯
```

Bob is an adult without an email. Carol is not an adult, so the shape does not apply.

## Annotate one constraint

The severity and the message of a shape apply to all its constraints. An annotation changes them for only one constraint:

- `sh:severity` sets the severity of the results.
- `sh:message` sets the message of the results.
- `sh:deactivated true` disables the constraint.

These are the shapes `examples/shacl12/annotations_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:PersonShape a sh:NodeShape ;
  sh:targetClass :Person ;
  sh:property :nameShape .

:nameShape a sh:PropertyShape ;
  sh:path :name ;
  sh:datatype xsd:string ;
  sh:minCount 1 {| sh:severity sh:Warning ; sh:message "The person has no name" |} ;
  sh:maxCount 1 {| sh:deactivated true |} .
```

This is the data `examples/shacl12/annotations_data.ttl`:

```turtle
PREFIX : <http://example.org/>

:alice a :Person ; :name "Alice" , "Alice Smith" .
:bob   a :Person .
:carol a :Person ; :name 23 .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/annotations_shapes.ttl examples/shacl12/annotations_data.ttl -r compact
╭──────────────┬────────┬────────────────────────────────┬───────┬───────────────────┬──────────────╮
│ Severity     │ Node   │ Component                      │ Path  │ Value             │ Source shape │
├──────────────┼────────┼────────────────────────────────┼───────┼───────────────────┼──────────────┤
│ sh:Warning   │ :bob   │ sh:MinCountConstraintComponent │ :name │                   │ :nameShape   │
├──────────────┼────────┼────────────────────────────────┼───────┼───────────────────┼──────────────┤
│ sh:Violation │ :carol │ sh:DatatypeConstraintComponent │ :name │ "23"^^xsd:integer │ :nameShape   │
╰──────────────┴────────┴────────────────────────────────┴───────┴───────────────────┴──────────────╯
```

Alice has two names, but the constraint `sh:maxCount` is not active. The result of Bob is a warning.

`sh:deactivated` also disables one property shape, as in `sh:property :nameShape {| sh:deactivated true |}`.

## Targets in the data

The data can say that a node must conform to a shape. The property is `sh:shape`.

These are the shapes `examples/shacl12/shape_target_shapes.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:PersonShape a sh:NodeShape ;
  sh:property :nameShape .

:nameShape a sh:PropertyShape ;
  sh:path :name ;
  sh:minCount 1 .
```

This is the data `examples/shacl12/shape_target_data.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:alice sh:shape :PersonShape ; :name "Alice" .
:bob   sh:shape :PersonShape .
:carol :knows :bob .
```

```sh
$ rudof shacl-validate --shapes examples/shacl12/shape_target_shapes.ttl examples/shacl12/shape_target_data.ttl -r compact
╭──────────────┬──────┬────────────────────────────────┬───────┬───────┬──────────────╮
│ Severity     │ Node │ Component                      │ Path  │ Value │ Source shape │
├──────────────┼──────┼────────────────────────────────┼───────┼───────┼──────────────┤
│ sh:Violation │ :bob │ sh:MinCountConstraintComponent │ :name │       │ :nameShape   │
╰──────────────┴──────┴────────────────────────────────┴───────┴───────┴──────────────╯
```

`:carol` is not a target of the shape, so rudof does not validate it.

## Limits

- [`rudof convert`](../cli_usage/convert.md) converts the lists in `sh:class`, `sh:datatype` and `sh:nodeKind`. It returns an error for `sh:condition`, for `sh:deactivated` in an annotation, and for the other constraints of this page.
- An annotation of `sh:reifierShape` or `sh:reificationRequired` has no effect.

## See also

- [`rudof shacl-validate`](../cli_usage/shacl_validate.md)
- [SHACL for RDF 1.2](./shacl-rdf12.md)

# rudof pgschema

`rudof pgschema` reads a [PG-Schema](https://arxiv.org/abs/2211.10962) and shows its node types and edge types. PG-Schema describes the structure of labeled property graphs. rudof supports an extension of PG-Schema with property constraints (PG-Schema-PC).

## Example

The schema [`examples/property_graphs/demo.pgs`](https://github.com/rudof-project/rudof/tree/master/examples/property_graphs/demo.pgs):

```text
CREATE NODE TYPE ( PersonType : Person {
    name: STRING ||
    ( givenName: STRING, familyName: STRING ),
    OPTIONAL birthdate: DATE
}) ;

CREATE NODE TYPE ( StudentType : @PersonType & Student {
    id: INTEGER | STRING,
    email: STRING CHECK REGEX "^[\w.-]+@[\w.-]+\.\w+$",
    aliases: STRING *
}) ;

CREATE NODE TYPE ( CourseType: Course {
    name: STRING,
    credits: INTEGER CHECK (> 3)
});

CREATE EDGE TYPE (:@PersonType)
                 -[KnowsType : Knows { since: INTEGER }]->
                 (:@PersonType);
CREATE EDGE TYPE (:@StudentType)
                 -[EnrolledInType : EnrolledIn { start: INTEGER, end: INTEGER }]->
                 (:@CourseType)
```

```sh
$ rudof pgschema -s examples/property_graphs/demo.pgs
Property Graph Schema:
Node Types:
  (0): Content(Label(Person), (name: String(1) | givenName: String(1) , familyName: String(1)) , birthdate: Date(1) (optional))
  (1): Content(And(Ref(PersonType), Label(Student)), id: (Integer(1) ∪ String(1)) , email: (String(1) ∩ Condition((REGEX(^[\w.-]+@[\w.-]+\.\w+$))) , aliases: String(0..*))
  (2): Content(Label(Course), name: String(1) , credits: (Integer(1) ∩ Condition((> 3))))
Edge Types:
  (0): EdgeType((Ref(PersonType))-[Content(Label(Knows), since: Integer(1))]->(Ref(PersonType)))
  (1): EdgeType((Ref(StudentType))-[Content(Label(EnrolledIn), start: Integer(1) , end: Integer(1))]->(Ref(CourseType)))
```

To validate a property graph with the schema, use [`pgschema-validate`](./pgschema_validate.md).

## Options

```text
$ rudof pgschema --help
Show information about Property Graph Schemas

Usage: rudof pgschema [OPTIONS]

Options:
  -s, --schema <INPUT>          Schema, FILE, URI or - for stdin. If omitted, shows the currently loaded schema
  -f, --format <FORMAT>         PGSchema format [default: pgschemac] [possible values: pgschemac]
      --base <IRI>              Base Schema (used to resolve relative IRIs in Schema)
  -r, --result-format <FORMAT>  Result schema format [default: pgschemac] [possible values: pgschemac]
  -t, --show-time <BOOL>        Show processing time [possible values: true, false]
      --show-schema <BOOL>      Show schema [possible values: true, false]
  -c, --config-file <FILE>      Config file name
  -o, --output-file <FILE>      Output file name, default = terminal
      --force-overwrite         Force overwrite to output file if it already exists
  -h, --help                    Print help
```

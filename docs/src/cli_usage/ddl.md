# rudof ddl

`rudof ddl` makes a property graph schema from RDF data. It writes the schema as DDL, the statements that create the tables of a database. It does not open a database. Use it to see the schema before you load the data.

```sh
rudof ddl <data...> --dialect <cypher|gql>
```

You can also use it in [`rudof shell`](./shell.md#working-with-a-ladybugdb-database).

rudof reads the schema from the data:

- Each class in an `rdf:type` triple becomes a node table. The table has one column per predicate, and an `id` primary key column with the subject IRI.
- Each predicate whose value is an IRI with a type becomes a relationship table.

## Dialects
### `--dialect cypher`

The DDL of LadybugDB and Kùzu:

```sh
$ rudof ddl examples/user.ttl --dialect cypher
CREATE NODE TABLE Person (id STRING, knows STRING, name STRING, status STRING, PRIMARY KEY(id));
CREATE REL TABLE knows (FROM Person TO Person);
```

[`rudof load`](./load.md) runs the same statements before it inserts the data.

### `--dialect gql`

A graph type in the style of the GQL standard (ISO), with `NODE TYPE` and `EDGE TYPE` declarations:

```sh
$ rudof ddl examples/user.ttl --dialect gql
CREATE GRAPH TYPE rudof_graph (
  NODE TYPE Person (id STRING, knows STRING, name STRING, status STRING),
  EDGE TYPE knows (FROM Person TO Person)
);
```

`--graph-type-name <NAME>` changes the name of the graph type.

## Use the DDL in another tool

rudof writes the progress messages to stderr, and the DDL to stdout. So you can send the DDL to another tool:

```sh
rudof ddl data.ttl --dialect cypher 2>/dev/null | cypher-shell
```

## DDL and PG-Schema

rudof also has [PG-Schema](./pgschema.md) commands. PG-Schema and DDL both describe node types with properties, and edge types between nodes. Use `pgschema-validate` to validate a property graph. Use `ddl` to create the tables of a database.

`ddl` reads RDF data only. It cannot read a PG-Schema yet.

## Options

```text
$ rudof ddl --help
Generate property graph DDL (cypher | gql) derived from RDF data

Usage: rudof ddl [OPTIONS] <DATA>...

Arguments:
  <DATA>...
          RDF data files used to derive the property graph schema

Options:
  -d, --dialect <DIALECT>
          DDL dialect: cypher | gql

          Possible values:
          - cypher: LadybugDB/Kùzu-style Cypher DDL (`CREATE NODE TABLE` / `CREATE REL TABLE`)
          - gql:    ISO GQL-style graph type DDL (`CREATE GRAPH TYPE` with `NODE TYPE` / `EDGE TYPE`)

          [default: cypher]

      --graph-type-name <NAME>
          Graph type name used by the gql dialect

          [default: rudof_graph]

  -t, --data-format <FORMAT>
          RDF Data format

          [default: turtle]
          [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]

      --base-data <IRI>
          Base IRI for data

      --reader-mode <MODE>
          RDF Reader mode

          [default: strict]
          [possible values: lax, strict]

  -o, --output-file <FILE>
          Output file name, default = terminal

      --force-overwrite
          Force overwrite to output file if it already exists

  -h, --help
          Print help (see a summary with '-h')
```

## See also

- [`rudof load`](./load.md): create the tables and load the data.
- [`rudof connect`](./connect.md#full-workflow): the full workflow, with an example.
- [`rudof pgschema`](./pgschema.md): show a PG-Schema.

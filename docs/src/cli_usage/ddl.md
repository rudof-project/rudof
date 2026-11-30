# rudof ddl

`rudof ddl` derives a property graph schema from RDF data and generates the DDL needed to materialize it in a property graph database. It is stateless: it never opens a database, which makes it useful to inspect the schema before loading anything.

```sh
rudof ddl <data...> --dialect <cypher|gql>
```

Also works inside [`rudof shell`](./shell.md#working-with-a-ladybugdb-database), the same as any other subcommand.

The schema is discovered from the data:

- Each class in an `rdf:type` triple becomes a node table. The table has one column per predicate, and an `id` primary key column with the subject IRI.
- Every predicate whose object is an IRI referring to a typed node becomes a **relationship table**.

## Dialects
### `--dialect cypher`

LadybugDB/Kùzu-style Cypher DDL:

```sh
$ rudof ddl examples/user.ttl --dialect cypher
CREATE NODE TABLE Person (id STRING, knows STRING, name STRING, status STRING, PRIMARY KEY(id));
CREATE REL TABLE knows (FROM Person TO Person);
```

These are exactly the statements that [`rudof load`](./load.md) applies to the database before inserting data.

### `--dialect gql`

ISO GQL-style graph type DDL (`CREATE GRAPH TYPE` with `NODE TYPE`/`EDGE TYPE` declarations), which documents the graph type in the dialect of the GQL standard:

```sh
$ rudof ddl examples/user.ttl --dialect gql
CREATE GRAPH TYPE rudof_graph (
  NODE TYPE Person (id STRING, knows STRING, name STRING, status STRING),
  EDGE TYPE knows (FROM Person TO Person)
);
```

The name of the graph type can be customized with `--graph-type-name <NAME>`.

## Relationship with `pgschema`
rudof also supports [PG-Schema](./pgschema.md), to validate YARS-PG property graph data with `rudof pgschema-validate`. `ddl` is the DDL counterpart of that support. Both work on property graph schemas: node types with properties, and edge types with endpoints. They differ only in the output: `pgschema` writes PG-Schema, and `ddl` writes executable Cypher or GQL DDL.

The schema model of `ddl` does not depend on a dialect. A future version can feed a PG-Schema (`.pgs` file) directly to the DDL output, for example `rudof ddl --schema user.pgs --dialect cypher`. It can also write a PG-Schema from RDF data. This connects RDF and SHACL with storage technologies for graphs, such as Cypher and GQL.

The other direction is `--backend lbug`. Commands that load RDF (`data`, `shacl-validate` and others) accept it, next to `memory`, `qlever` and `endpoint=...` (see [RDF backends](../guides/backends.md)). But rudof cannot yet read a LadybugDB graph back as RDF for SHACL validation. So this value fails with a clear error.

## Options

| Option | Description |
|--------|-------------|
| `<DATA>...` | RDF data files used to derive the schema |
| `--dialect <DIALECT>` | `cypher` (default) or `gql` |
| `--graph-type-name <NAME>` | Graph type name used by the `gql` dialect |
| `-t, --data-format <FORMAT>` | RDF data format (default: `turtle`) |
| `--base-data <IRI>` | Base IRI for the data |
| `--reader-mode <MODE>` | RDF reader mode (default: `strict`) |
| `-o, --output-file <FILE>` | Write the DDL to a file instead of the terminal |

Progress messages are written to stderr, so the generated DDL on stdout can be piped directly to another tool:

```sh
rudof ddl data.ttl --dialect cypher 2>/dev/null | cypher-shell
```

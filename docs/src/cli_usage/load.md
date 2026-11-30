# rudof load

`rudof load` copies RDF data into a LadybugDB property graph database. It validates the data with SHACL and derives a property graph schema. The DDL of the database then constrains later changes. It is the load step of the [full `connect`/`ddl`/`load`/`query` workflow](./connect.md#full-workflow).

```sh
rudof load <data...> [--shapes <shapes...>]
```

Also works inside [`rudof shell`](./shell.md#working-with-a-ladybugdb-database), the same as any other subcommand.

The database can be selected in two ways (in this order of precedence):

1. `--db <PATH>`: open the LadybugDB database at the given path.
2. A connection details file written by [`rudof connect`](./connect.md) (default: `.rudof-connection.toml` in the current directory, or the file given with `--connection <FILE>`).

Example:

```sh
$ rudof connect examples/db.lbug
$ rudof load examples/user_no_errors.ttl --shapes examples/user_shapes.ttl
Loaded 19 triples from RDF data
Loaded SHACL shapes (4 shapes)
SHACL validation PASSED ✓
Creating schema (1 node table(s), 1 relationship table(s)) and loading data...
  Created node table: Person
  Created relationship table: knows (Person → Person)
  Inserted 5 node(s)
  Inserted 4 relationship(s)
  ✓ Load complete!
```

## What it does
1. **Loads the RDF data** into an in-memory store.
2. **Validates the data with SHACL** (unless `--skip-validation` is given): either against the shapes graph given with `--shapes`, or against shapes embedded in the data itself. Any validation violation aborts the load, so the database only ever receives conforming data.
3. It derives a property graph schema from the data: classes from `rdf:type`, properties from predicates, and relationships from predicates with IRI objects. This is the same schema that [`rudof ddl`](./ddl.md) prints.
4. **Applies the DDL**: creates the node and relationship tables (existing tables are left untouched).
5. **Copies the data**: inserts nodes and relationships through Cypher `CREATE` statements.

The node and relationship tables are the schema of the database, so the database rejects later changes that do not conform to the DDL. This is necessary, but it does not guarantee full SHACL conformance. To validate the data again, run `rudof shacl-validate` on the RDF source again, or load it again.

## Querying the loaded data
Use [`rudof query --dialect cypher`](./connect.md#querying-with-cypher) to run Cypher queries against the loaded database.

## Options

| Option | Description |
|--------|-------------|
| `<DATA>...` | RDF data files to load |
| `--db <PATH>` | Path to the LadybugDB database (overrides connection details) |
| `--connection <FILE>` | Connection details file (default: `.rudof-connection.toml`) |
| `--skip-validation` | Copy the data without SHACL validation |
| `-s, --shapes <INPUT>` | The shapes graph: a file, a URI or `-`. If not set, the shapes come from the data |
| `-f, --shapes-format <FORMAT>` | Shapes file format (default: `turtle`) |
| `--base-shapes <IRI>` | Base IRI for the shapes |
| `-t, --data-format <FORMAT>` | RDF data format (default: `turtle`) |
| `--base-data <IRI>` | Base IRI for the data |
| `--reader-mode <MODE>` | RDF reader mode (default: `strict`) |

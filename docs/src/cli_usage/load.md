# rudof load

`rudof load` copies RDF data into a LadybugDB property graph database. It first validates the data with SHACL. It is the load step of the [full `connect`/`ddl`/`load`/`query` workflow](./connect.md#full-workflow).

```sh
rudof load <data...> [--shapes <shapes...>]
```

You can also use it in [`rudof shell`](./shell.md#working-with-a-ladybugdb-database).

There are two ways to select the database. The first one has priority:

1. `--db <PATH>`: open the LadybugDB database at the given path.
2. A connection details file written by [`rudof connect`](./connect.md) (default: `.rudof-connection.toml` in the current directory, or the file given with `--connection <FILE>`).

For example, connect to a database first:

```sh
rudof connect examples/db.lbug
```

Then load the data:

```sh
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

`load` does these steps:

1. It reads the RDF data.
2. It validates the data with SHACL. The shapes come from `--shapes`, or from the data. If the data does not conform, the command stops and the database does not change. `--skip-validation` skips this step.
3. It makes a property graph schema from the data: classes from `rdf:type`, properties from predicates, and relationships from predicates with IRI objects. This is the same schema that [`rudof ddl`](./ddl.md) prints.
4. It creates the tables of the nodes and the relationships. It does not change the tables that exist.
5. It inserts the nodes and the relationships.

The node and relationship tables are the schema of the database, so the database rejects later changes that do not conform to the DDL. This is necessary, but it does not guarantee full SHACL conformance. To validate the data again, run `rudof shacl-validate` on the RDF source again, or load it again.

## Querying the loaded data
Use [`rudof query --dialect cypher`](./connect.md#querying-with-cypher) to run Cypher queries against the loaded database.

## Options

```text
$ rudof load --help
Load RDF data into a LadybugDB property graph database

Usage: rudof load [OPTIONS] <DATA>...

Arguments:
  <DATA>...  RDF data files to load

Options:
      --db <PATH>               Path to the LadybugDB database directory (overrides connection details)
      --connection <FILE>       Connection details file written by `rudof connect` (default: .rudof-connection.toml)
      --skip-validation         Skip SHACL validation and just copy the data (the database DDL enforces conformance)
  -t, --data-format <FORMAT>    RDF Data format [default: turtle] [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]
      --base-data <IRI>         Base IRI for data
      --reader-mode <MODE>      RDF Reader mode [default: strict] [possible values: lax, strict]
  -s, --shapes <INPUT>          Shapes graph: file, URI or -, if not set, it assumes the shapes come from the data
  -f, --shapes-format <FORMAT>  Shapes file format [default: turtle] [possible values: internal, turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, json, plantuml, svg, png, html]
      --base-shapes <IRI>       Base IRI for shapes
  -h, --help                    Print help
```

## See also

- [`rudof connect`](./connect.md): create a database, or connect to one.
- [`rudof ddl`](./ddl.md): show the schema of the database without loading the data.
- [`rudof shacl-validate`](./shacl_validate.md): validate the data with the same shapes.

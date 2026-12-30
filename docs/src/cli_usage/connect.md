# rudof connect

`rudof connect` opens a [LadybugDB](https://github.com/LadybugDB/ladybug) database, and creates it if necessary. It writes the connection details to a small file. The next commands read this file.

```sh
rudof connect <path-to-db>
```

You can also use it in [`rudof shell`](./shell.md#working-with-a-ladybugdb-database).

Example:

```sh
$ rudof connect examples/db.lbug
LadybugDB database opened successfully
  Path: examples/db.lbug
  Builder storage version: 43
  Library source: release:LadybugDB/ladybug/latest
  Connection details stored in '.rudof-connection.toml' (used by `load` and `query --dialect cypher`)
```

## Why a connection file?
On the command line, rudof keeps nothing in memory between two commands. So `connect` writes the connection details to a file, and `load` and `query --dialect cypher` read it.

The connection file is a normal TOML file. You can read it and edit it:

```toml
backend = "lbug"
path = "examples/db.lbug"
read_only = false
```

## Backends
`--backend` is the same option as in the rest of rudof (see [RDF backends](../guides/backends.md)): `memory`, `qlever`, `endpoint=<URL_OR_NAME>` and `lbug`. At the moment, `connect` can open only `lbug` ([LadybugDB](https://github.com/LadybugDB/ladybug)), so it is the default. Any other value is an error, for example:

```sh
$ rudof connect --backend memory some/path
Error: Property Graph database error: Unsupported database engine 'memory'. Valid engines are: lbug
```

The connection file has the backend in its `backend` field.

## Full workflow
This example connects to a database, shows the schema, loads RDF data and runs a query. The file `data.ttl` has two users:

```turtle
@prefix : <http://example.org/> .

:alice a :User ;
    :name "Alice" ;
    :knows :bob .

:bob a :User ;
    :name "Bob" .
```

The file `shapes.ttl` has a SHACL shape. Each user needs a name:

```turtle
@prefix : <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

:UserShape a sh:NodeShape ;
    sh:targetClass :User ;
    sh:property [
        sh:path :name ;
        sh:datatype xsd:string ;
        sh:minCount 1 ;
    ] .
```

1. Create the database and connect to it. The command writes `.rudof-connection.toml`, so the next commands do not need the path.

   ```sh
   $ rudof connect db.lbug
   LadybugDB database opened successfully
     Path: db.lbug
     Builder storage version: 43
     Library source: release:LadybugDB/ladybug/latest
     Connection details stored in '.rudof-connection.toml' (used by `load` and `query --dialect cypher`)
   ```

2. Show the DDL that rudof makes from the data (see [`ddl`](./ddl.md)). This command does not change the database. Make sure that the schema is correct before you load the data:

   ```sh
   $ rudof ddl data.ttl --dialect cypher
   CREATE NODE TABLE User (id STRING, knows STRING, name STRING, PRIMARY KEY(id));
   CREATE REL TABLE knows (FROM User TO User);
   ```

3. Validate and load the data (see [`load`](./load.md)). If the data does not conform to the shapes, the command stops. If it conforms, the command creates the tables and inserts the data:

   ```sh
   $ rudof load data.ttl --shapes shapes.ttl
   Loaded 5 triples from RDF data
   Loaded SHACL shapes (2 shapes)
   SHACL validation PASSED ✓
   Creating schema (1 node table(s), 1 relationship table(s)) and loading data...
     Created node table: User
     Created relationship table: knows (User → User)
     Inserted 2 node(s)
     Inserted 1 relationship(s)
     ✓ Load complete!
   ```

4. Query the loaded data with Cypher (see [Querying with Cypher](#querying-with-cypher)). The command uses the same connection file, so it needs no `--db`:

   ```sh
   $ rudof query --dialect cypher -q "MATCH (n:User) RETURN n.name ORDER BY n.name"
   Query result (2 tuples, 1 columns):
   Columns: ["n.name"]
   Compiling time: 12.93ms, Execution time: 1.34ms
     ["Alice"]
     ["Bob"]
   ```

The same four commands work in [`rudof shell`](./shell.md#working-with-a-ladybugdb-database).

## Querying with Cypher
The [`query`](./query.md) command also runs Cypher queries against a LadybugDB database. Give the query with `-q`/`--query`, as for SPARQL. Select the database with `--db <PATH>`, or with the connection file that `rudof connect` writes:

```sh
rudof query --dialect cypher -q "MATCH (n:User) RETURN n.name"
rudof query --dialect cypher -q "MATCH (a:User)-[:knows]->(b:User) RETURN a.name, b.name" --db db.lbug
```

The query can also be in a file, for example `-q query.cypher`.

The default value of `--dialect` is `sparql`. `--db`, `--connection` and `--read-only` are errors without `--dialect cypher`, because they have no meaning for a SPARQL query.

## In-memory databases

`--in-memory` (`-m`) creates a database in memory. The database disappears when the command ends. So `connect` does not write the connection file, and the next commands cannot use this database.

## Options

```text
$ rudof connect --help
Connect to (or create) a LadybugDB database and store the connection details

Usage: rudof connect [OPTIONS] [PATH]

Arguments:
  [PATH]  Path to the database directory Path to the database directory (not needed with --in-memory)

Options:
      --backend <BACKEND>  Backend to connect to (memory | qlever | lbug | endpoint=<URL_OR_NAME>). Only lbug can actually be connected to today; other values are rejected with a clear error. [default: lbug]
  -m, --in-memory          Create the database in memory (transient: connection details cannot be persisted)
  -r, --read-only          Open the database in read-only mode
      --connection <FILE>  File where connection details are stored (default: .rudof-connection.toml)
  -h, --help               Print help
```

## See also

- [`rudof load`](./load.md): validate RDF data with SHACL and copy it into the connected database
- [`rudof query --dialect cypher`](./connect.md#querying-with-cypher): run Cypher queries against the connected database
- [`rudof ddl`](./ddl.md): generate the DDL for a property graph database without opening one
- [RDF backends](../guides/backends.md): the values of `--backend` for the commands that read RDF data

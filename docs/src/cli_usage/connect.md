# rudof connect

`rudof connect` opens a [LadybugDB](https://github.com/LadybugDB/ladybug) database, and creates it if necessary. It writes the connection details to a small file, so that later commands, which have no state, can reuse them.

```sh
rudof connect <path-to-db>
```

Also works inside [`rudof shell`](./shell.md#working-with-a-ladybugdb-database), the same as any other subcommand.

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
The `rudof` CLI is intentionally stateless: every command takes all its parameters and is deterministic. `connect` is the only command with a side effect: it writes the connection details to a file that `load` and `query --dialect cypher` consume.

The connection file is a regular TOML file that can be inspected, committed or edited:

```toml
backend = "lbug"
path = "/absolute/path/to/db.lbug"
read_only = false
```

## Backends
`--backend` is the same option as in the rest of rudof (see [RDF backends](../guides/backends.md)): `memory`, `qlever`, `endpoint=<URL_OR_NAME>` and `lbug`. At the moment, `connect` can open only `lbug` ([LadybugDB](https://github.com/LadybugDB/ladybug)), so it is the default. Any other value is rejected with a clear error, for example:

```sh
$ rudof connect --backend memory some/path
Error: Property Graph database error: Unsupported database engine 'memory'. Valid engines are: lbug
```

`connect` uses the shared `--backend` option, not an option of its own. So a future backend that supports connections, such as a networked triple store like Jena Fuseki or GraphDB, needs only a new `BackendSpec` variant. The connection file stores the choice in its `backend` field. `load` and `query --dialect cypher` read that field to open the database.

## Full workflow
Connect, preview the DDL, validate and load, then query.

You usually use `connect`, `ddl`, `load` and `query --dialect cypher` together. Connect to a database, optionally preview the schema that rudof derives, validate and load RDF data, and then query it with Cypher.

Given a small dataset and matching SHACL shapes:

```turtle
# data.ttl
@prefix : <http://example.org/> .

:alice a :User ;
    :name "Alice" ;
    :knows :bob .

:bob a :User ;
    :name "Bob" .
```

```turtle
# shapes.ttl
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

1. Connect to the database, and create it. This is the only command that changes something: it writes `.rudof-connection.toml`, so the next commands do not repeat the path.

   ```sh
   $ rudof connect db.lbug
   LadybugDB database opened successfully
     Path: db.lbug
     Connection details stored in '.rudof-connection.toml' (used by `load` and `query --dialect cypher`)
   ```

2. Preview the DDL that rudof derives from the data (see [`ddl`](./ddl.md)). This command has no state and does not change the database. Use it to make sure that the schema is correct before you load anything:

   ```sh
   $ rudof ddl data.ttl --dialect cypher
   CREATE NODE TABLE User (id STRING, knows STRING, name STRING, PRIMARY KEY(id));
   CREATE REL TABLE knows (FROM User TO User);
   ```

3. **Validate and load** the data (see [`load`](./load.md)): validates against the SHACL shapes, aborting on any violation, then applies that same DDL and inserts the data.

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
     ["Alice"]
     ["Bob"]
   ```

The same four commands work in the same way in [`rudof shell`](./shell.md#working-with-a-ladybugdb-database), one per line. The connection stays between lines, as it does between separate CLI runs.

## Querying with Cypher
The [`query`](./query.md) command also runs Cypher queries against a LadybugDB database. Give the query with `-q`/`--query`, as for SPARQL. Select the database with `--db <PATH>`, or with the connection file that `rudof connect` writes:

```sh
rudof query --dialect cypher -q "MATCH (n:User) RETURN n.name"
rudof query --dialect cypher -q "MATCH (a:User)-[:knows]->(b:User) RETURN a.name, b.name" --db examples/db.lbug
rudof query --dialect cypher -q query.cypher
```

`--dialect` defaults to `sparql`, so `rudof query -q ...` works as before. `--db`, `--connection` and `--read-only` are errors without `--dialect cypher`, because they have no meaning for a SPARQL query.

## Options

| Option | Description |
|--------|-------------|
| `<PATH>` | Path to the database directory |
| `--backend <BACKEND>` | The backend to connect to. The default is `lbug`, the only one that supports connections at the moment. See [Backends](#backends) |
| `--in-memory`, `-m` | Create a transient in-memory database |
| `--read-only`, `-r` | Open the database in read-only mode |
| `--connection <FILE>` | Connection details file (default: `.rudof-connection.toml`) |

In-memory databases cannot be reused by later commands because they do not outlive the process, so `connect --in-memory` explicitly refuses to store connection details.

## See also

- [`rudof load`](./load.md): validate RDF data with SHACL and copy it into the connected database
- [`rudof query --dialect cypher`](./connect.md#querying-with-cypher): run Cypher queries against the connected database
- [`rudof ddl`](./ddl.md): generate the DDL for a property graph database without opening one
- [The `--backend` flag](../guides/backends.md): the same flag/type as `--backend` above, used by `data`/`node`/`query`/`shacl*`/`validate` to select an RDF backend

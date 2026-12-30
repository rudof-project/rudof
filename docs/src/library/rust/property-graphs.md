# Property graphs

Validate property graphs with PG-Schema, draw them, and use the embedded property graph database.

## PG-Schema validation
```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{InputSpec, DataFormat, PgSchemaFormat, ResultPgSchemaValidationFormat};
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());
let pg_data_input = vec![InputSpec::from_str(
    r#"
        (n1 {"Student"}["name": "Alice", "age": 23])
        (n2_wrong {"Student"}["name": "Bob", "age": 12])
        (n3_wrong {"Student"}["name": "Carol", "age": "unknown"])
    "#,
).unwrap()];

// Load Property Graph data into Rudof's state
rudof.load_data()
    .with_data(&pg_data_input)
    .with_data_format(&DataFormat::Pg)
    .execute()
    .unwrap();

let pg_schema_input = InputSpec::from_str(
    r#"
        CREATE NODE TYPE ( AdultStudentType: Student {
            name: STRING ,
            age: INTEGER CHECK > 18
        })
    "#).unwrap();

// Load Property Graph Schema into Rudof's state
rudof.load_pg_schema(&pg_schema_input)
    .with_pg_schema_format(&PgSchemaFormat::PgSchemaC)
    .execute()
    .unwrap();

// Serialize the loaded Property Graph Schema to standard output
rudof.serialize_pg_schema(&mut std::io::stdout())
    .with_result_pg_schema_format(&PgSchemaFormat::PgSchemaC)
    .execute()
    .unwrap();

let typemap_input = InputSpec::from_str(
    r#"
        n1: AdultStudentType,
        n2_wrong: AdultStudentType,
        n3_wrong: AdultStudentType
    "#,).unwrap();

// Load typemap into Rudof's state
rudof.load_typemap(&typemap_input).execute().unwrap();

// Run validation storing the result into Rudof´s state
rudof.validate_pgschema().execute().unwrap();

// Serialize the validation results to standard output
rudof.serialize_pgschema_validation_results(&mut std::io::stdout())
    .with_result_pg_schema_validation_format(&ResultPgSchemaValidationFormat::Compact)
    .with_show_colors(false)
    .execute()
    .unwrap();

// Reset Property Graph schema shapes state
rudof.reset_pg_schema().execute();
// Reset typemap state
rudof.reset_typemap().execute();
// Reset Property Graph schema validation state (PG schema, typemap and validation results)
rudof.reset_pg_schema_validation().execute();
```

## Property graph visualization

`serialize_data` draws the loaded property graph with the `PlantUML`, `Svg`, `Png` and `Html` result formats. `serialize_pg_schema` draws the loaded PG-Schema with the same formats of `PgSchemaFormat`. Each node and each edge is a box with its labels over its properties. The `[pg.visualization]` section of the configuration changes the appearance. See [Property graph visualization](../../cli_usage/data.md#property-graph-visualization).

```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{DataFormat, InputSpec, ResultDataFormat};
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());
let pg_data_input = vec![InputSpec::from_str(
    r#"
        (n1 {Person} [ name: "Tim Berners-Lee", birthDate: 1955 ])
        (n2 {City, Metropolis} [ name: "London" ])
        (n1) - (r1 {birthPlace}) -> (n2)
    "#,
).unwrap()];

rudof.load_data()
    .with_data(&pg_data_input)
    .with_data_format(&DataFormat::Pg)
    .execute()
    .unwrap();

// Write the graph as PlantUML. `ResultDataFormat::Svg`, `Png` and `Html` draw it.
rudof.serialize_data(&mut std::io::stdout())
    .with_result_data_format(&ResultDataFormat::PlantUML)
    .execute()
    .unwrap();
```

## Property graph database

rudof includes an embedded property graph database. It needs the `pg-db` feature, which is on by default. It is available on native targets only.

```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{DataFormat, DdlDialect, InputSpec};
use std::path::Path;
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());
let data = vec![InputSpec::from_str(
    r#"
        prefix : <http://example.org/>
        :alice a :Person ; :name "Alice" ; :knows :bob .
        :bob a :Person ; :name "Bob" .
    "#
).unwrap()];

// Show the DDL that creates the node and edge tables for this data
let ddl = rudof.pg_db_ddl(&data)
    .with_dialect(&DdlDialect::Cypher)
    .with_data_format(&DataFormat::Turtle)
    .execute()
    .unwrap();
println!("{ddl}");

// Create the database in the folder of the program, connect to it and load the data
let info = rudof.connect_pg_db(Some(Path::new("people.lbug"))).execute().unwrap();
println!("storage version {}", info.storage_version);
let (nodes, edges) = rudof.load_pg_db(&data, &mut std::io::stdout())
    .with_data_format(&DataFormat::Turtle)
    .execute()
    .unwrap();

// Run a Cypher query
let query = InputSpec::from_str("MATCH (p) RETURN count(p)").unwrap();
let result = rudof.query_cypher(&query).execute().unwrap();
println!("{:?} {:?}", result.columns, result.rows);

rudof.reset_pg_db_connection().execute();
```

The [connect](../../cli_usage/connect.md), [load](../../cli_usage/load.md) and [ddl](../../cli_usage/ddl.md) pages of the user manual show the same operations in the command line tool.

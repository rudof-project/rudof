# Data generation and materialization

Generate synthetic RDF data from a schema, and build RDF graphs from Map semantic actions.

## Data generation
```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{DataFormat, InputSpec, GenerationSchemaFormat};
use std::path::PathBuf;
use std::str::FromStr;

let rudof = Rudof::new(RudofConfig::default());
let schema_input = InputSpec::from_str(
    r#"
        prefix : <http://example.org/>
        :User { :name . }
    "#).unwrap();

// Generate synthetic data asynchronously.
// `execute` is async, so it needs an async runtime such as Tokio.
let output = PathBuf::from("generated.ttl");
rudof.generate_data(&schema_input, &GenerationSchemaFormat::ShEx, Some(10))
    .with_output(&output)
    .with_parallel(4)
    .with_result_generation_format(&DataFormat::Turtle)
    .with_seed(42)
    .execute()
    .await
    .unwrap();
```

## Materialization

`materialize` builds an RDF graph from a ShEx schema with [Map semantic actions](https://shex.io/shex-semantics/index.html#semantic-actions) and a MapState file. The MapState binds the mapped variables to RDF nodes.

```rust
use rudof_lib::{Rudof, RudofConfig};
use rudof_lib::formats::{InputSpec, ResultDataFormat, ShExFormat};
use std::path::Path;
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());
let schema = InputSpec::from_str("examples/shex/person_map.shex").unwrap();
rudof.load_shex_schema(&schema)
    .with_shex_schema_format(&ShExFormat::ShExC)
    .execute()
    .unwrap();

// The MapState binds http://example.org/name and http://example.org/email
rudof.load_map_state(Path::new("examples/shex/person_map_state.json")).execute().unwrap();

rudof.materialize(&mut std::io::stdout())
    .with_initial_node_iri("http://example.org/alice")
    .with_result_format(&ResultDataFormat::Turtle)
    .execute()
    .unwrap();

// Write the current MapState as JSON
rudof.serialize_map_state(&mut std::io::stdout()).execute().unwrap();
```

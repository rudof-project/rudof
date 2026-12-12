# Rules and inference

Infer RDF triples from the loaded data with [SPARQL 1.2 RL](https://www.w3.org/TR/sparql12-rl/) rules. This is what the [`infer`](../../cli_usage/infer.md) command uses.

## Infer triples

```rust
use rudof_lib::formats::{DataFormat, InferenceStrategy, InputSpec, ResultDataFormat, RulesFormat};
use rudof_lib::{Rudof, RudofConfig};
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());

let data = InputSpec::from_str(r#"
    prefix : <http://example.org/>
    :alice :parent :bob .
    :bob   :parent :carol .
"#)?;
rudof.load_data().with_data(&[data]).with_data_format(&DataFormat::Turtle).execute()?;

let rules = InputSpec::from_str(r#"
    PREFIX : <http://example.org/>
    RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
    RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
"#)?;
rudof.load_rules(&rules).with_rules_format(&RulesFormat::Srl).execute()?;

// Write the inferred triples, without the triples of the data
let report = rudof
    .serialize_inference(&mut std::io::stdout())
    .with_strategy(&InferenceStrategy::Naive)
    .with_result_format(&ResultDataFormat::NTriples)
    .execute()?;
println!("{} inferred triples", report.triples);

// Clear the rules
rudof.reset_rules().execute();
```

The program writes this output. The order of the triples can change from one run to the next.

```text
<http://example.org/bob> <http://example.org/ancestor> <http://example.org/carol> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/bob> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> .
3 inferred triples
```

## Send the triples to a sink

`rudof.infer(&mut sink)` writes the inferred triples into any `RdfSink` of `rudof_rdf_sink`. For example, a `SparqlUpdateSink` sends them to a SPARQL Update endpoint. `infer` does not call `finish` on the sink, so the caller must call it.

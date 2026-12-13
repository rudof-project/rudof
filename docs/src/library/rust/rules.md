# Rules and inference

Infer RDF triples from the loaded data with [SPARQL 1.2 RL](https://www.w3.org/TR/sparql12-rl/) rules or with [SHACL 1.2 inference rules](https://www.w3.org/TR/shacl12-rules/). This is what the [`infer`](../../cli_usage/infer.md) command uses.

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

## SHACL 1.2 inference rules

`infer_shacl` runs the rules of the loaded SHACL shapes graph. `serialize_shacl_inference` writes the inferred triples in an RDF format. `with_rule_sets` selects the rules of some rule sets only. A rule set is an IRI or a prefixed name of the shapes graph.

```rust
use rudof_lib::formats::{DataFormat, InputSpec, ResultDataFormat, ShaclFormat};
use rudof_lib::types::GraphSink;
use rudof_lib::{Rudof, RudofConfig};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use std::str::FromStr;

let mut rudof = Rudof::new(RudofConfig::default());

let data = InputSpec::from_str(r#"
    prefix : <http://example.org/>
    :r1 a :Rectangle ; :width 2 ; :height 3 .
    :r2 a :Rectangle ; :width 4 ; :height 4 .
"#)?;
rudof.load_data().with_data(&[data]).with_data_format(&DataFormat::Turtle).execute()?;

let shapes = InputSpec::from_str(r#"
    prefix :    <http://example.org/>
    prefix sh:  <http://www.w3.org/ns/shacl#>
    prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>

    :RectangleShape a sh:NodeShape ;
      sh:targetClass :Rectangle ;
      sh:rule :SquareRule .

    :SquareRule a sh:TripleRule ;
      sh:condition [ sh:property [ sh:path :width ; sh:equals :height ] ] ;
      sh:predicate rdf:type ;
      sh:object :Square .

    :Squares a sh:RuleSet ; sh:hasRule :SquareRule .
"#)?;
rudof.load_shacl_shapes().with_shacl_schema(&shapes).with_shacl_schema_format(&ShaclFormat::Turtle).execute()?;

// Write the inferred triples of the rules of the rule set :Squares
let rule_sets = vec![":Squares".to_string()];
let report = rudof
    .serialize_shacl_inference(&mut std::io::stdout())
    .with_rule_sets(&rule_sets)
    .with_result_format(&ResultDataFormat::NTriples)
    .execute()?;
println!("{} inferred triples", report.triples);

// Or add them to a graph, or to any other RdfSink
let mut sink = GraphSink::new(OxigraphInMemory::new());
rudof.infer_shacl(&mut sink).execute()?;
```

The program writes this output:

```text
<http://example.org/r2> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Square> .
1 inferred triples
```

Like `infer`, `infer_shacl` does not call `finish` on the sink.

If the shapes graph has `sh:entailment sh:RulesEntailment`, the SHACL validation runs the rules first. The validation then sees the inferred triples too. The `shacl` crate has the rules engine in its `rules` module. `shacl::rules::infer` returns the inferred triples, and `shacl::rules::entail` adds them to a graph.

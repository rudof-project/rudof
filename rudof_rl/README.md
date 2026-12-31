# rudof_rl

[![crates.io](https://img.shields.io/crates/v/rudof_rl.svg)](https://crates.io/crates/rudof_rl)
[![docs.rs](https://img.shields.io/docsrs/rudof_rl)](https://docs.rs/rudof_rl)

A parser and an inference engine for [SPARQL 1.2 RL](https://www.w3.org/TR/sparql12-rl/), the SPARQL rule language. A rule set adds triples to an RDF graph. The engine reads the base graph from any `NeighsRDF` graph of `rudof_rdf`. It writes the inferred triples into any `BuildRDF` graph or into an `RdfSink` of `rudof_rdf_sink`.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_rl
```

## Usage

A rule set goes through three steps:

1. `RuleSetParser::parse` reads the compact syntax into the AST, a `RuleSet`.
2. `RuleSetIR::compile` checks the rule set and stratifies the rules into a `RuleSetIR`.
3. `RuleSetIR::infer` applies the rules to a base graph and returns an `InferenceGraph`.

```rust
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use rudof_rdf_sink::{RdfSink, WriterSink};
use rudof_rl::{RuleSetIR, RuleSetParser};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rules = r"
        PREFIX : <http://example.org/>
        RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
        RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
    ";
    let data = r"
        PREFIX : <http://example.org/>
        :alice :parent :bob .
        :bob :parent :carol .
    ";
    let rule_set = RuleSetParser::parse(rules, None)?;
    let ir = RuleSetIR::compile(&rule_set)?;
    let base = OxigraphInMemory::from_str(data, &RDFFormat::Turtle, None, &ReaderMode::Strict)?;
    let inferred = ir.infer(&base)?;

    let mut sink = WriterSink::new(std::io::stdout());
    inferred.write_to(&mut sink)?;
    sink.finish()?;
    Ok(())
}
```

This is `examples/ancestors.rs`. `cargo run -p rudof_rl --example ancestors` prints:

```text
<http://example.org/bob> <http://example.org/ancestor> <http://example.org/carol> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/bob> .
<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> .
```

The inference graph only has the triples that are not in the base graph. To keep them in a graph, use `InferenceGraph::to_graph` or `InferenceGraph::add_to`.

`RuleSetIR::check_well_formed` checks a rule set without stratifying it. `RuleSetParser::parse_path` reads a rule set from a file.

## Documentation

See the [API reference](https://docs.rs/rudof_rl) for all public types and functions.

## Limitations

- `IMPORTS` is not supported. `RuleSetIR::compile` returns `CompileError::ImportsNotSupported`.
- On `wasm32-unknown-unknown`, there is no clock, so `NOW()` returns `1970-01-01T00:00:00Z`.

## Internals

The crate has the same layout as the ShEx implementation in `shex_ast`.

| Module | Contents |
| --- | --- |
| `compact` | The parser of the compact syntax, written with `nom`. It follows the layout of `shex_ast::compact`. The grammar gives a concrete syntax tree. `RuleSetParser` resolves prefixes and expands the shorthands, such as collections, property paths and reifiers, into triple patterns. |
| `ast` | The abstract syntax: `RuleSet`, `Rule`, `RuleElement`, `TriplePattern` and `Expression`. |
| `ir` | The internal representation. Variables become numbered slots, and blank nodes of a rule body become variables. The module also checks well-formedness, builds the dependency graph and computes the strata. |
| `engine` | The evaluation of rules and rule sets, the SPARQL expressions and functions, and the aggregates. |
| `term` | The RDF terms. A literal keeps its lexical form, so the engine gives the same terms as the data. |

### Evaluation

The engine follows the evaluation algorithm of the specification:

- It evaluates the strata in order.
- In each stratum, it evaluates each run-once rule one time. Then it evaluates the general rules until they give no new triples.
- `WHERE GROUND` and `NOT GROUND` match the base graph and the `DATA` triples are not part of it.
- Each solution of a rule gives fresh blank nodes for the blank nodes of the rule head.
- An error in a `FILTER` or a `SET` drops the solution. An error in an aggregate drops the group.

The blank nodes of the `DATA` blocks and the new blank nodes never have the labels of the blank nodes of the base graph.

### Tests

The tests use the [SPARQL 1.2 RL test suite](https://github.com/w3c/data-shapes/tree/gh-pages/shacl12-test-suite/tests/sparql-rl). It is a git submodule in `tests/data-shapes`:

```sh
git submodule update --init rudof_rl/tests/data-shapes
cargo test -p rudof_rl
```

The crate [`srl_testsuite`](https://github.com/rudof-project/rudof/tree/master/srl_testsuite) runs the tests. It also shows the results on the command line, and it writes the implementation report for the W3C.

To update the test suite, update the submodule. `tests/known_failures.txt` lists the tests that do not pass yet. To write it again, run:

```sh
cargo test -p rudof_rl --test sparql_rl_testsuite -- --bless
```

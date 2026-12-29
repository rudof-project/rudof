//! In a closed shape, `EXTRA` only accepts more values of the predicates that the triple
//! expression uses, as the semantics of `matchesShape` in the ShEx specification says.

use rudof_iri::IriS;
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use shex_ast::ir::shape_label::ShapeLabel;
use shex_ast::ir::{map_state::MapState, schema_ir::SchemaIR, semantic_actions_registry::SemanticActionsRegistry};
use shex_ast::{Node, ResolveMethod, ShExParser, ir::ast2ir::AST2IR};
use shex_validation::{Validator, ValidatorConfig};

fn compile(schema_src: &str, config: &ValidatorConfig) -> SchemaIR {
    let base = IriS::new_unchecked("http://example.org/");
    let ast = ShExParser::parse(schema_src, Some(base.clone()), &base).expect("parse schema");
    let mut map_state = MapState::default();
    let registry = SemanticActionsRegistry::default();
    registry.set_map_state(&mut map_state);
    let mut compiler = AST2IR::new(&ResolveMethod::default(), map_state);
    let mut compiled = SchemaIR::new(registry);
    compiler
        .compile(
            &ast,
            &base,
            &Some(base.clone()),
            &mut compiled,
            config.external_resolvers(),
        )
        .expect("compile to IR");
    compiled
}

/// Whether `:a` conforms to `:S`.
fn conforms(schema: &str, data: &str) -> bool {
    let config = ValidatorConfig::default();
    let compiled = compile(&format!("PREFIX : <http://example.org/>\n{schema}"), &config);
    let mut validator = Validator::new(&compiled, &config).expect("validator");
    let data = format!("PREFIX : <http://example.org/>\n{data}");
    let graph = OxigraphInMemory::from_str(&data, &RDFFormat::Turtle, None, &ReaderMode::Strict).expect("parse graph");
    let node = Node::parse("http://example.org/a", None).expect("parse focus");
    let label = ShapeLabel::iri(IriS::new_unchecked("http://example.org/S"));
    let result = validator
        .validate_node_shape(&node, &label, &graph, &compiled, &Some(graph.prefixmap().clone()))
        .expect("validate");
    result.get_info(&node, &label).expect("status").is_conformant()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_shape_rejects_an_extra_predicate_without_constraints() {
        for (schema, data) in [
            (":S CLOSED EXTRA :p { :q . }", ":a :q 1 ; :p 2 ."),
            (":S CLOSED EXTRA :p { }", ":a :p 2 ."),
            // The constraint is on the incoming triples
            (":S CLOSED EXTRA :p { ^:p . }", ":b :p :a . :a :p 2 ."),
            (
                ":T { :q . } :S EXTENDS @:T CLOSED EXTRA :p { :r . }",
                ":a :q 1 ; :r 1 ; :p 2 .",
            ),
            (
                ":T { :q . } OR { :s . } :S EXTENDS @:T CLOSED EXTRA :p { :r . }",
                ":a :q 1 ; :r 1 ; :p 2 .",
            ),
        ] {
            assert!(!conforms(schema, data), "{schema} accepts {data}");
        }
    }

    #[test]
    fn a_closed_shape_accepts_the_extra_values_of_its_predicates() {
        for (schema, data) in [
            (":S CLOSED EXTRA :p { :q . ; :p [ 1 ] }", ":a :q 1 ; :p 1 , 2 ."),
            (":S CLOSED EXTRA :p { :q . ; :p [ 1 ] ? }", ":a :q 1 ; :p 2 ."),
            (
                ":T { :p [ 1 ] } :S EXTENDS @:T CLOSED EXTRA :p { :r . }",
                ":a :p 1 , 2 ; :r 1 .",
            ),
            (
                ":T { :p [ 1 ] } OR { :s . } :S EXTENDS @:T CLOSED EXTRA :p { :r . }",
                ":a :p 1 , 2 ; :r 1 .",
            ),
        ] {
            assert!(conforms(schema, data), "{schema} rejects {data}");
        }
    }

    #[test]
    fn an_open_shape_accepts_any_predicate_without_constraints() {
        assert!(conforms(":S EXTRA :p { :q . }", ":a :q 1 ; :p 2 ; :r 3 ."));
    }

    // shex.js gives the same results
    #[test]
    fn extra_applies_to_the_incoming_triples() {
        for (schema, data) in [
            (":S EXTRA :p { ^:p [ :b ] }", ":b :p :a . :c :p :a ."),
            (":S EXTRA :p { ^:p [ :b ] ? }", ":c :p :a ."),
            (":S CLOSED EXTRA :p { ^:p [ :b ] }", ":b :p :a . :c :p :a ."),
            (
                ":S EXTRA :p { :p [ :x ] ; ^:p [ :b ] }",
                ":a :p :x , :y . :b :p :a . :c :p :a .",
            ),
            (
                ":S EXTRA :p { ^:p @:T } :T { :n [ 1 ] }",
                ":b :p :a ; :n 1 . :c :p :a ; :n 2 .",
            ),
        ] {
            assert!(conforms(schema, data), "{schema} rejects {data}");
        }
        for (schema, data) in [
            (":S { ^:p [ :b ] }", ":b :p :a . :c :p :a ."),
            (":S EXTRA :q { ^:p [ :b ] }", ":b :p :a . :c :p :a ."),
            (":S EXTRA :p { ^:p [ :b ] }", ":c :p :a ."),
            // `EXTRA` does not permit more triples that match
            (":S EXTRA :p { ^:p . }", ":b :p :a . :c :p :a ."),
        ] {
            assert!(!conforms(schema, data), "{schema} accepts {data}");
        }
    }
}

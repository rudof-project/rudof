//! A value whose predicate has several triple constraints must match one of them, also if all the
//! constraints are optional.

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

    const OPTIONAL: [&str; 6] = [
        ":S { :p [ :b ] ? ; :p [ :c ] ? }",
        ":S { :p [ :b ] * ; :p [ :c ] * }",
        ":S { :p [ :b ] ? | :p [ :c ] ? }",
        ":S { ( :p [ :b ] ; :p [ :c ] ) ? }",
        ":S CLOSED { :p [ :b ] ? ; :p [ :c ] ? }",
        ":T { :p [ :b ] ? } :S EXTENDS @:T { :p [ :c ] ? }",
    ];

    #[test]
    fn a_value_that_no_optional_constraint_matches_is_rejected() {
        for schema in OPTIONAL {
            for data in [":a :p :d .", ":a :p :d , :e .", ":a :p :b , :c , :d ."] {
                assert!(!conforms(schema, data), "{schema} accepts {data}");
            }
        }
        let schema = ":S { ^:p [ :b ] ? ; ^:p [ :c ] ? }";
        assert!(!conforms(schema, ":d :p :a ."), "{schema}");
    }

    #[test]
    fn optional_constraints_accept_no_values() {
        for schema in OPTIONAL {
            assert!(conforms(schema, ":x :p :a ."), "{schema}");
        }
    }

    #[test]
    fn extra_accepts_a_value_that_no_optional_constraint_matches() {
        assert!(conforms(":S EXTRA :p { :p [ :b ] ? ; :p [ :c ] ? }", ":a :p :d ."));
    }
}

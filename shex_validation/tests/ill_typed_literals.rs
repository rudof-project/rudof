//! A literal whose lexical form is ill-typed for its datatype does not match that datatype:
//! `xsd:date`, `xsd:time` and `xsd:int`, as the numeric types (issue #980).

use rudof_iri::IriS;
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use shex_ast::ir::shape_label::ShapeLabel;
use shex_ast::ir::{map_state::MapState, schema_ir::SchemaIR, semantic_actions_registry::SemanticActionsRegistry};
use shex_ast::{Node, ResolveMethod, ShExParser, ir::ast2ir::AST2IR};
use shex_validation::{Validator, ValidatorConfig};

const SCHEMA: &str = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:D { :d xsd:date }
:T { :t xsd:time }
:I { :i xsd:int }
"#;

const DATA: &str = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:goodDate :d "2024-02-29"^^xsd:date .
:badMonth :d "2024-13-45"^^xsd:date .
:badDay :d "2024-02-30"^^xsd:date .
:goodTime :t "13:20:00"^^xsd:time .
:badTime :t "25:61:00"^^xsd:time .
:goodInt :i "-2147483648"^^xsd:int .
:notANumber :i "not-a-number"^^xsd:int .
:tooBig :i "2147483648"^^xsd:int .
"#;

/// Whether `node` conforms to `shape`.
fn conforms(node: &str, shape: &str) -> bool {
    let config = ValidatorConfig::default();
    let base = IriS::new_unchecked("http://example.org/");
    let ast = ShExParser::parse(SCHEMA, Some(base.clone()), &base).expect("parse schema");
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
    let mut validator = Validator::new(&compiled, &config).expect("validator");
    let graph = OxigraphInMemory::from_str(DATA, &RDFFormat::Turtle, None, &ReaderMode::Strict).expect("parse graph");
    let node = Node::parse(&format!("http://example.org/{node}"), None).expect("parse focus");
    let shape = ShapeLabel::iri(IriS::new_unchecked(&format!("http://example.org/{shape}")));
    let result = validator
        .validate_node_shape(&node, &shape, &graph, &compiled, &Some(graph.prefixmap().clone()))
        .expect("validate");
    result.get_info(&node, &shape).expect("status").is_conformant()
}

#[test]
fn valid_dates_times_and_ints_conform() {
    assert!(conforms("goodDate", "D"));
    assert!(conforms("goodTime", "T"));
    assert!(conforms("goodInt", "I"));
}

#[test]
fn ill_typed_dates_times_and_ints_do_not_conform() {
    for (node, shape) in [
        ("badMonth", "D"),
        ("badDay", "D"),
        ("badTime", "T"),
        ("notANumber", "I"),
        ("tooBig", "I"),
    ] {
        assert!(!conforms(node, shape), ":{node} conforms to :{shape}");
    }
}

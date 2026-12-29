//! ShEx for RDF 1.2: what the conformance suite of `shex_testsuite` does not check.

use rudof_iri::IriS;
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use shex_ast::ir::{map_state::MapState, schema_ir::SchemaIR, semantic_actions_registry::SemanticActionsRegistry};
use shex_ast::shapemap::ResultShapeMap;
use shex_ast::{ResolveMethod, ShExParser, ShapeMapParser, ir::ast2ir::AST2IR};
use shex_validation::{Validator, ValidatorConfig};

const PREFIXES: &str = "PREFIX : <http://example.org/>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
";

fn validate(schema: &str, data: &str, shapemap: &str) -> ResultShapeMap {
    let config = ValidatorConfig::default();
    let base = IriS::new_unchecked("http://example.org/");
    let ast = ShExParser::parse(&format!("{PREFIXES}{schema}"), None, &base).expect("parse schema");
    let map_state = MapState::default();
    let mut compiled = SchemaIR::new(SemanticActionsRegistry::default());
    AST2IR::new(&ResolveMethod::default(), map_state)
        .compile(&ast, &base, &None, &mut compiled, config.external_resolvers())
        .expect("compile to IR");
    let data = format!("{PREFIXES}{data}");
    let graph = OxigraphInMemory::from_str(&data, &RDFFormat::Turtle, None, &ReaderMode::Strict).expect("parse graph");
    let prefixmap = Some(graph.prefixmap().clone());
    let shapemap =
        ShapeMapParser::parse(shapemap, &prefixmap, &None, &ast.prefixmap(), &None).expect("parse shape map");
    let validator = Validator::new(&compiled, &config).expect("validator");
    validator
        .validate_shapemap(&shapemap, &graph, &compiled, &prefixmap)
        .expect("validate")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_conform(schema: &str, data: &str, shapemap: &str) -> bool {
        let result = validate(schema, data, shapemap);
        assert!(result.iter().next().is_some(), "{shapemap} selects no nodes");
        result.iter().all(|(_, _, status)| status.is_conformant())
    }

    #[test]
    fn a_reference_to_the_same_shape_in_a_reifier_block() {
        let schema = ":S { :p @:S * {| :by @:S |} }";
        let data = ":a :p :b {| :by :a |} .";
        assert!(all_conform(schema, data, ":a@:S, :b@:S"));
        assert!(!all_conform(schema, ":a :p :b {| :by :c |} . :c :p :b .", ":a@:S"));
    }

    #[test]
    fn the_errors_say_what_failed() {
        for (schema, data, node, expected) in [
            (":S TRIPLE(IRI :p IRI)", "", ":a", "it is not a triple term"),
            (":S TRIPLE(IRI :p IRI)", "", "<<( :a :q :b )>>", "its predicate is"),
            (":S TRIPLE(IRI :p LITERAL)", "", "<<( :a :p :b )>>", "the object of"),
            (":S ASSERTED TRIPLE", "", "<<( :a :p :b )>>", "is not in the graph"),
            (":S { NONASSERTED :p . }", ":a :p :b .", ":a", "NONASSERTED :p"),
            (":S { :p . {| :by . |} }", ":a :p :b .", ":a", "reifier"),
            (
                ":S CLOSED NONASSERTED { }",
                ":r rdf:reifies <<( :a :p :b )>> .",
                ":a",
                "NONASSERTED :p",
            ),
        ] {
            let result = validate(schema, data, &format!("{node}@:S"));
            let shown: String = result.iter().map(|(_, _, status)| status.reason()).collect();
            assert!(shown.contains(expected), "{schema}\n{shown}");
        }
    }
}

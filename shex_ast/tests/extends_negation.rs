//! A negation in a cycle through `EXTENDS`.

#[cfg(test)]
mod tests {
    use rudof_iri::IriS;
    use shex_ast::ir::ast2ir::AST2IR;
    use shex_ast::ir::external_resolver::ExternalShapeResolverRegistry;
    use shex_ast::ir::map_state::MapState;
    use shex_ast::ir::schema_ir::SchemaIR;
    use shex_ast::ir::semantic_actions_registry::SemanticActionsRegistry;
    use shex_ast::{ResolveMethod, ShExParser};

    fn has_neg_cycle(schema: &str) -> bool {
        let base = IriS::new_unchecked("http://example.org/");
        let ast = ShExParser::parse(&format!("PREFIX : <http://example.org/>\n{schema}"), None, &base).unwrap();
        let mut compiled = SchemaIR::new(SemanticActionsRegistry::default());
        AST2IR::new(&ResolveMethod::default(), MapState::default())
            .compile(
                &ast,
                &base,
                &None,
                &mut compiled,
                &ExternalShapeResolverRegistry::default(),
            )
            .unwrap();
        compiled.has_neg_cycle()
    }

    #[test]
    fn a_shape_and_its_base_depend_on_each_other() {
        // A node conforms to `:T` if it conforms to `:S`
        assert!(has_neg_cycle(":S EXTENDS @:T { :q NOT @:T } :T { :p . }"));
        assert!(has_neg_cycle(":S EXTENDS @:T { :q . } :T { :p NOT @:S }"));
        assert!(!has_neg_cycle(":S EXTENDS @:T { :q @:T } :T { :p @:S }"));
        assert!(!has_neg_cycle(":S EXTENDS @:T { :q NOT @:U } :T { :p . } :U { :r . }"));
    }
}

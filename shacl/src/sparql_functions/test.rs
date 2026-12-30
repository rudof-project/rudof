//! The rules of <https://www.w3.org/TR/shacl12-node-expr/#sparql-functions>. The test suite of the
//! W3C has an example of each function.

#[cfg(feature = "sparql")]
#[cfg(test)]
mod tests {
    use crate::ir::{IRNodeExpr, IRSchema};
    use crate::node_functions::Scope;
    use crate::rdf::ShaclParser;
    use crate::sparql_functions::SparqlFunction;
    use crate::validator::RecursionSemantics;
    use crate::validator::engine::NativeEngine;
    use rudof_rdf::rdf_core::term::Object;
    use rudof_rdf::rdf_core::vocabs::{RdfVocabulary, SparqlVocab};
    use rudof_rdf::rdf_core::{Any, BuildRDF, NeighsRDF, RDFFormat, Rdf};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

    const PREFIXES: &str = "PREFIX : <http://example.org/>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
";

    /// A graph with an expression and data, and the node of the expression.
    fn parse(expression: &str) -> (OxigraphInMemory, <OxigraphInMemory as Rdf>::Term) {
        let text = format!(
            "{PREFIXES}:test :expression {expression} .\n:focus :p 1 , 2 ; :q 7 ; :class :Class .\n:a a :Class , :Other . :b a :Other ."
        );
        let mut graph = OxigraphInMemory::from_str(&text, &RDFFormat::Turtle, None, &ReaderMode::Strict)
            .unwrap_or_else(|e| panic!("{expression}: {e}"));
        graph.ensure_store().unwrap();
        let predicate: <OxigraphInMemory as Rdf>::IRI =
            rudof_iri::IriS::new_unchecked("http://example.org/expression").into();
        let term = graph
            .triples_matching(&Any, &predicate, &Any)
            .unwrap()
            .next()
            .unwrap()
            .object;
        (graph, term)
    }

    /// The values of an expression, or an error.
    fn evaluate(expression: &str) -> Result<Vec<Object>, String> {
        let (graph, term) = parse(expression);
        let mut parser = ShaclParser::new(graph.clone());
        let ast = parser.parse().map_err(|e| e.to_string())?;
        let expr = parser.parse_node_expr(&term).map_err(|e| e.to_string())?;
        let mut ir = IRSchema::compile(&ast).map_err(|e| e.to_string())?;
        let expr = IRNodeExpr::compile(&expr, &ast, &mut ir).map_err(|e| e.to_string())?;
        let focus = rudof_iri::IriS::new_unchecked("http://example.org/focus").into();
        let mut engine = NativeEngine::new(RecursionSemantics::default());
        let values = expr
            .evaluate(&graph, &focus, &Scope::new(), &mut engine, &ir)
            .map_err(|e| e.to_string())?;
        values
            .iter()
            .map(|value| OxigraphInMemory::term_as_object(value).map_err(|e| e.to_string()))
            .collect()
    }

    /// Checks the only value of an expression. The constant is also a node expression.
    fn assert_value(expression: &str, expected: &str) {
        let expected = evaluate(expected).unwrap();
        assert_eq!(expected.len(), 1);
        assert_eq!(evaluate(expression), Ok(expected), "{expression}");
    }

    fn assert_failure(expression: &str) {
        let result = evaluate(expression);
        assert!(result.is_err(), "{expression} should be a failure: {result:?}");
    }

    /// A failing argument, an unbound one, and one with two nodes.
    const FAILING: &str = "[ sparql:abs ( \"x\" ) ]";
    const UNBOUND: &str = "[ shnex:var \"unbound\" ]";
    const TWO_NODES: &str = "[ shnex:pathValues :p ]";

    #[test]
    fn the_names_are_the_ones_of_the_vocabulary() {
        // From https://www.w3.org/ns/shacl-node-expr-sparql
        let names = "abs bnode bound ceil coalesce concat contains datatype day divide encode-for-uri equals floor \
        greater-than greater-than-or-equal hasLang hasLangdir hours if iri isBlank isIRI isLiteral isNumeric isTriple \
        isURI lang langMatches langdir lcase less-than less-than-or-equal logical-and logical-not logical-or md5 \
        minutes month multiply not-equals now object plus predicate rand regex replace round sameTerm sameValue \
        seconds sha1 sha256 sha384 sha512 str strafter strbefore strdt strends strlang strlangdir strlen strstarts \
        struuid subject substr subtract timezone triple tz ucase unary-minus unary-plus uri uuid year";
        for name in names.split_whitespace() {
            let iri = format!("{}{name}", SparqlVocab::BASE);
            let function = SparqlFunction::from_iri(&iri).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(function.iri().as_str(), iri);
        }
        assert_eq!(SparqlFunction::from_iri("http://www.w3.org/ns/sparql#other"), None);
        assert_eq!(SparqlFunction::from_iri("http://example.org/abs"), None);
    }

    #[test]
    fn the_arguments_are_a_list_or_one_expression() {
        assert_value("[ sparql:abs ( -42 ) ]", "42");
        assert_value("[ sparql:abs -42 ]", "42");
        assert_value("[ sparql:abs [ sparql:subtract ( 1 43 ) ] ]", "42");
        assert_value("[ sparql:isLiteral ( [ sparql:struuid () ] ) ]", "true");
        // An object that is a list is always the list of arguments
        assert_failure("[ sparql:abs ( ( -1 -2 ) ) ]");
    }

    #[test]
    fn an_expression_has_one_known_function_with_its_number_of_arguments() {
        for expression in [
            "[ sparql:plus ( 1 ) ]",
            "[ sparql:abs ( 1 2 ) ]",
            "[ sparql:abs () ]",
            "[ sparql:now ( 1 ) ]",
            "[ sparql:other ( 1 ) ]",
            "[ sparql:abs ( 1 ) ; sparql:ceil ( 1 ) ]",
            "[ sparql:abs 1 , 2 ]",
            // The function is the only property
            "[ sparql:abs ( 1 ) ; shnex:count ( 1 ) ]",
            "[ sparql:abs ( 1 ) ; :other 2 ]",
        ] {
            assert_failure(expression);
        }
    }

    #[test]
    fn the_classes_of_instances_of_are_a_node_expression() {
        let instances = |classes: &str| evaluate(&format!("[ shnex:instancesOf {classes} ]")).map(|nodes| nodes.len());
        assert_eq!(instances(":Class"), Ok(1));
        assert_eq!(instances("[ shnex:pathValues :class ]"), Ok(1));
        // A node of both classes appears once
        assert_eq!(instances("( :Class :Other )"), Ok(2));
        assert_eq!(instances("[]"), Ok(0));
        assert_eq!(instances("()"), Ok(0));
        for classes in ["42", "( :Class 42 )", "[ shnex:pathValues :q ]"] {
            assert!(instances(classes).is_err(), "{classes}");
        }
    }

    #[test]
    fn an_error_in_a_class_is_an_error_of_the_evaluation() {
        assert_value("[ sparql:coalesce ( [ shnex:instancesOf 42 ] 1 ) ]", "1");
        assert_failure("[ sparql:plus ( [ shnex:var \"unbound\" ] [ shnex:instancesOf 42 ] ) ]");
    }

    #[test]
    fn an_argument_has_the_focus_node_of_the_expression() {
        assert_value("[ sparql:plus ( [ shnex:pathValues :q ] 1 ) ]", "8");
        assert_value("[ sparql:isIRI ( [ shnex:var \"focusNode\" ] ) ]", "true");
    }

    #[test]
    fn an_unbound_argument_gives_no_values() {
        assert_eq!(evaluate(&format!("[ sparql:ucase ( {UNBOUND} ) ]")), Ok(vec![]));
        assert_eq!(evaluate(&format!("[ sparql:plus ( 1 {UNBOUND} ) ]")), Ok(vec![]));
    }

    #[test]
    fn an_error_is_a_failure_and_goes_before_an_unbound_argument() {
        for expression in [
            FAILING.to_owned(),
            "[ sparql:divide ( 1 0 ) ]".to_owned(),
            format!("[ sparql:abs ( {TWO_NODES} ) ]"),
            format!("[ sparql:plus ( {UNBOUND} {FAILING} ) ]"),
            format!("[ sparql:plus ( {FAILING} {UNBOUND} ) ]"),
            format!("[ sparql:plus ( {UNBOUND} {TWO_NODES} ) ]"),
            // An expression that is not a SPARQL function
            "[ sparql:ucase ( [ shnex:sum \"x\" ] ) ]".to_owned(),
        ] {
            assert_failure(&expression);
        }
    }

    #[test]
    fn bound_accepts_an_unbound_argument() {
        assert_value(&format!("[ sparql:bound ( {UNBOUND} ) ]"), "false");
        assert_value("[ sparql:bound ( [ shnex:pathValues :q ] ) ]", "true");
        assert_failure(&format!("[ sparql:bound ( {FAILING} ) ]"));
    }

    #[test]
    fn coalesce_is_the_first_argument_with_a_value() {
        assert_value(
            &format!("[ sparql:coalesce ( {UNBOUND} {FAILING} {TWO_NODES} \"ok\" {FAILING} ) ]"),
            "\"ok\"",
        );
        assert_failure(&format!("[ sparql:coalesce ( {UNBOUND} {FAILING} ) ]"));
    }

    #[test]
    fn if_only_evaluates_the_selected_branch() {
        for other in [UNBOUND, FAILING, TWO_NODES] {
            assert_value(&format!("[ sparql:if ( true \"yes\" {other} ) ]"), "\"yes\"");
            assert_value(&format!("[ sparql:if ( false {other} \"no\" ) ]"), "\"no\"");
            assert_failure(&format!("[ sparql:if ( true {other} \"no\" ) ]"));
            assert_failure(&format!("[ sparql:if ( false \"yes\" {other} ) ]"));
            assert_failure(&format!("[ sparql:if ( {other} \"yes\" \"no\" ) ]"));
        }
    }

    #[test]
    fn logical_operators_ignore_an_error_that_does_not_decide() {
        for (function, decisive) in [("logical-and", "false"), ("logical-or", "true")] {
            let other = if decisive == "true" { "false" } else { "true" };
            for error in [UNBOUND, FAILING, TWO_NODES] {
                assert_value(&format!("[ sparql:{function} ( {decisive} {error} ) ]"), decisive);
                assert_value(&format!("[ sparql:{function} ( {error} {decisive} ) ]"), decisive);
                assert_failure(&format!("[ sparql:{function} ( {other} {error} ) ]"));
                assert_failure(&format!("[ sparql:{function} ( {error} {other} ) ]"));
            }
            assert_value(&format!("[ sparql:{function} ( {other} {other} ) ]"), other);
            assert_value(&format!("[ sparql:{function} ( {other} {decisive} ) ]"), decisive);
        }
    }

    #[test]
    fn conditions_have_an_effective_boolean_value() {
        for (value, expected) in [
            ("true", "true"),
            ("\"a\"", "true"),
            ("\"\"", "false"),
            ("1", "true"),
            ("0", "false"),
            ("0.0", "false"),
            ("0e0", "false"),
            ("\"NaN\"^^xsd:double", "false"),
        ] {
            assert_value(&format!("[ sparql:if ( {value} true false ) ]"), expected);
            assert_value(
                &format!("[ sparql:logical-not ( [ sparql:logical-not ( {value} ) ] ) ]"),
                expected,
            );
        }
        // SPARQL 1.2 has an error for an ill-typed literal, which was false in SPARQL 1.1
        for value in [
            "\"x\"^^xsd:integer",
            "\"x\"^^xsd:boolean",
            ":a",
            "\"a\"@en",
            "\"2020-01-01\"^^xsd:date",
            "<<( :s :p :o )>>",
        ] {
            assert_failure(&format!("[ sparql:if ( {value} true false ) ]"));
        }
    }

    #[test]
    fn triple_terms_and_their_parts() {
        let triple = "<<( :s :p \"o\"@en )>>";
        assert_value(&format!("[ sparql:isTriple ( {triple} ) ]"), "true");
        assert_value("[ sparql:isTriple ( :a ) ]", "false");
        assert_value(&format!("[ sparql:subject ( {triple} ) ]"), ":s");
        assert_value(&format!("[ sparql:predicate ( {triple} ) ]"), ":p");
        assert_value(&format!("[ sparql:object ( {triple} ) ]"), "\"o\"@en");
        assert_value("[ sparql:triple ( :s :p \"o\"@en ) ]", triple);
        assert_value(
            &format!("[ sparql:object ( [ sparql:triple ( :s :p {triple} ) ] ) ]"),
            triple,
        );
        assert_failure("[ sparql:subject ( :a ) ]");
        assert_failure("[ sparql:triple ( \"s\" :p :o ) ]");
        assert_failure("[ sparql:triple ( :s \"p\" :o ) ]");
        assert_failure(&format!("[ sparql:triple ( {triple} :p :o ) ]"));
    }

    #[test]
    fn languages_and_directions() {
        for (literal, lang, direction) in [
            ("\"a\"@en", "en", ""),
            ("\"a\"@ar--rtl", "ar", "rtl"),
            ("\"a\"", "", ""),
            ("1", "", ""),
        ] {
            assert_value(&format!("[ sparql:lang ( {literal} ) ]"), &format!("\"{lang}\""));
            assert_value(
                &format!("[ sparql:langdir ( {literal} ) ]"),
                &format!("\"{direction}\""),
            );
            assert_value(
                &format!("[ sparql:hasLang ( {literal} ) ]"),
                &(!lang.is_empty()).to_string(),
            );
            assert_value(
                &format!("[ sparql:hasLangdir ( {literal} ) ]"),
                &(!direction.is_empty()).to_string(),
            );
        }
        // SPARQL 1.2 also accepts any term
        assert_value("[ sparql:hasLang ( :a ) ]", "false");
        assert_failure("[ sparql:lang ( :a ) ]");
    }

    #[test]
    fn terms_and_values_can_be_the_same() {
        assert_value("[ sparql:sameTerm ( 1 1.0 ) ]", "false");
        assert_value("[ sparql:sameTerm ( 1 01 ) ]", "false");
        assert_value("[ sparql:sameTerm ( \"a\"@en \"a\"@EN ) ]", "true");
        for (a, b, expected) in [
            ("1", "1.0", "true"),
            ("1", "01", "true"),
            ("1", "2", "false"),
            (":a", ":a", "true"),
            (":a", ":b", "false"),
            (":a", "\"a\"", "false"),
            ("<<( :s :p 1 )>>", "<<( :s :p 1 )>>", "true"),
            ("<<( :s :p 1 )>>", ":s", "false"),
        ] {
            assert_value(&format!("[ sparql:sameValue ( {a} {b} ) ]"), expected);
            assert_value(&format!("[ sparql:equals ( {a} {b} ) ]"), expected);
        }
        // They are only different for NaN
        for b in ["\"NaN\"^^xsd:double", "\"NaN\"^^xsd:float"] {
            assert_value(&format!("[ sparql:sameValue ( \"NaN\"^^xsd:double {b} ) ]"), "true");
            assert_value(&format!("[ sparql:equals ( \"NaN\"^^xsd:double {b} ) ]"), "false");
        }
        assert_value("[ sparql:sameValue ( 1e10 \"NaN\"^^xsd:double ) ]", "false");
    }

    #[test]
    fn numbers_with_and_without_a_sparql_engine() {
        // Two integers do not need the engine
        for (function, small, equal, big) in [
            ("equals", "false", "true", "false"),
            ("not-equals", "true", "false", "true"),
            ("less-than", "true", "false", "false"),
            ("less-than-or-equal", "true", "true", "false"),
            ("greater-than", "false", "false", "true"),
            ("greater-than-or-equal", "false", "true", "true"),
        ] {
            for (two, three, four) in [("2", "3", "4"), ("2.0", "3.0", "4.0"), ("2", "3", "4.0e0")] {
                assert_value(&format!("[ sparql:{function} ( {two} {three} ) ]"), small);
                assert_value(&format!("[ sparql:{function} ( {three} {three} ) ]"), equal);
                assert_value(&format!("[ sparql:{function} ( {four} {three} ) ]"), big);
            }
        }
        assert_value(
            "[ sparql:less-than-or-equal ( [ shnex:count [ shnex:pathValues :p ] ] 2 ) ]",
            "true",
        );
    }

    #[test]
    fn a_blank_node_can_be_an_argument() {
        assert_value("[ sparql:isBlank ( [ sparql:bnode () ] ) ]", "true");
        assert_failure("[ sparql:str ( [ sparql:bnode () ] ) ]");
        assert_value("[ sparql:equals ( [ sparql:bnode () ] [ sparql:bnode () ] ) ]", "false");
    }

    #[test]
    fn an_expression_is_the_same_after_writing_it() {
        let shapes = format!(
        "{PREFIXES}:S a sh:NodeShape ; sh:expression [ sparql:logical-and ( [ sparql:isTriple [ shnex:var \"focusNode\" ] ]
            [ sparql:sameTerm ( [ sparql:predicate ( [ shnex:var \"focusNode\" ] ) ] :p ) ] ) ] ; sh:nodeKind sh:TripleTerm ."
    );
        let parse = |text: &str| IRSchema::from_str(text, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        let schema = parse(&shapes);
        let graph: OxigraphInMemory = schema.build_graph().unwrap();
        let mut text = Vec::new();
        graph.serialize(&RDFFormat::NTriples, &mut text).unwrap();
        let text = String::from_utf8(text).unwrap();
        assert!(text.contains("TripleTerm"), "{text}");
        let components = |schema: &IRSchema| {
            let (_, shape) = schema.iter().next().unwrap();
            let mut components: Vec<_> = shape.components().iter().map(ToString::to_string).collect();
            components.sort();
            components
        };
        assert_eq!(components(&parse(&text)), components(&schema), "{text}");
    }
}

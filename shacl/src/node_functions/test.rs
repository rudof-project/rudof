//! The rules of the custom functions that the test suite of the W3C does not cover.

#[cfg(feature = "sparql")]
#[cfg(test)]
mod tests {
    use crate::ir::{IRNodeExpr, IRSchema};
    use crate::node_functions::Scope;
    use crate::rdf::{ShaclParser, ShaclWriter};
    use crate::validator::RecursionSemantics;
    use crate::validator::engine::NativeEngine;
    use rudof_iri::IriS;
    use rudof_rdf::rdf_core::{Any, NeighsRDF, RDFFormat, Rdf};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

    const PREFIXES: &str = "PREFIX : <http://example.org/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>
";

    const TWICE: &str = ":twice a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sparql:multiply ( [ shnex:arg 0 ] 2 ) ] .";

    const TOTAL: &str = ":Total a sh:NamedParameterExpressionFunction ;
  sh:parameter [ sh:path :total ; sh:keyParameter true ] , [ sh:path :start ; sh:optional true ] ;
  sh:bodyExpression [ sparql:plus (
    [ shnex:sum [ shnex:arg :total ] ]
    [ sparql:coalesce ( [ shnex:arg :start ] 0 ) ]
  ) ] .";

    fn graph(text: &str) -> OxigraphInMemory {
        let text = format!("{PREFIXES}{text}");
        OxigraphInMemory::from_str(&text, &RDFFormat::Turtle, None, &ReaderMode::Strict)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    fn schema(graph: &OxigraphInMemory) -> Result<IRSchema, String> {
        let ast = ShaclParser::new(graph.clone()).parse().map_err(|e| e.to_string())?;
        IRSchema::compile(&ast).map_err(|e| e.to_string())
    }

    /// The values of an expression with some functions, for the focus node `:focus`.
    fn evaluate(functions: &str, expression: &str) -> Result<Vec<String>, String> {
        evaluate_in(graph(&format!(
            "{functions}\n:test :expression {expression} .\n:focus :p 1 , 2 ."
        )))
    }

    fn evaluate_in(mut graph: OxigraphInMemory) -> Result<Vec<String>, String> {
        graph.ensure_store().map_err(|e| e.to_string())?;
        let predicate: <OxigraphInMemory as Rdf>::IRI = IriS::new_unchecked("http://example.org/expression").into();
        let mut expressions = graph
            .triples_matching(&Any, &predicate, &Any)
            .map_err(|e| e.to_string())?;
        let term = expressions.next().ok_or("no expression")?.object;
        drop(expressions);
        let mut parser = ShaclParser::new(graph.clone());
        let ast = parser.parse().map_err(|e| e.to_string())?;
        let expr = parser.parse_node_expr(&term).map_err(|e| e.to_string())?;
        let mut ir = IRSchema::compile(&ast).map_err(|e| e.to_string())?;
        let expr = IRNodeExpr::compile(&expr, &ast, &mut ir).map_err(|e| e.to_string())?;
        let focus = IriS::new_unchecked("http://example.org/focus").into();
        let mut engine = NativeEngine::new(RecursionSemantics::default());
        let values = expr
            .evaluate(&graph, &focus, &Scope::new(), &mut engine, &ir)
            .map_err(|e| e.to_string())?;
        Ok(values.iter().map(show).collect())
    }

    fn show(term: &<OxigraphInMemory as Rdf>::Term) -> String {
        match term {
            oxrdf::Term::Literal(literal) => literal.value().to_owned(),
            term => term.to_string(),
        }
    }

    fn values(values: &[&str]) -> Result<Vec<String>, String> {
        Ok(values.iter().map(ToString::to_string).collect())
    }

    #[track_caller]
    fn assert_error(result: Result<Vec<String>, String>, expected: &str) {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }

    #[test]
    fn the_shapes_graph_declares_the_properties_of_a_call() {
        assert_eq!(evaluate(TWICE, "[ :twice 21 ]"), values(&["42"]));
        assert_eq!(evaluate(TOTAL, "[ :total ( 1 2 ) ]"), values(&["3"]));
        assert_eq!(evaluate(TOTAL, "[ :total ( 1 2 ) ; :start 10 ]"), values(&["13"]));
        assert_error(evaluate("", "[ :twice 21 ]"), "not a well-formed node expression");
        // Without a body, it is only documentation
        let documentation = ":twice a sh:ListParameterExpressionFunction .";
        assert_error(
            evaluate(documentation, "[ :twice 21 ]"),
            "not a well-formed node expression",
        );
    }

    #[test]
    fn a_function_can_have_a_subclass_of_the_class_of_functions() {
        let functions = TWICE.replace("sh:ListParameterExpressionFunction", ":Function")
            + "\n:Function rdfs:subClassOf sh:ListParameterExpressionFunction .";
        assert_eq!(evaluate(&functions, "[ :twice 21 ]"), values(&["42"]));
    }

    #[test]
    fn a_call_has_one_function_and_one_value_for_each_parameter() {
        let both = format!("{TWICE}\n{TOTAL}");
        assert_error(evaluate(&both, "[ :twice 21 ; :total 1 ]"), "is a call to");
        assert_error(evaluate(TWICE, "[ :twice 21 ; :other 1 ]"), "other properties");
        assert_error(evaluate(TWICE, "[ :twice 21 , 22 ]"), "exactly one value");
        assert_error(evaluate(TOTAL, "[ :total 1 , 2 ]"), "exactly one value");
    }

    #[test]
    fn a_wrong_declaration_is_an_error() {
        let replace = |from: &str, to: &str| evaluate(&TOTAL.replace(from, to), "1");
        assert_error(
            replace("sh:keyParameter true", "sh:keyParameter false"),
            "sh:keyParameter true",
        );
        assert_error(replace("sh:path :start", "sh:path ( :a :b )"), "one IRI in sh:path");
        assert_error(
            replace(":Total a", ":Total sh:bodyExpression 1 ; a"),
            "more than one sh:bodyExpression",
        );
        assert_error(
            replace(":Total a", ":Total a sh:ListParameterExpressionFunction ,"),
            "list parameters and named parameters",
        );
        let same_key = format!("{TOTAL}\n{}", TOTAL.replace(":Total", ":Other"));
        assert_error(evaluate(&same_key, "1"), "key parameter of more than one function");
    }

    #[test]
    fn an_error_in_an_argument_of_a_list_goes_before_an_unbound_one() {
        let first = ":first a sh:ListParameterExpressionFunction ; sh:bodyExpression 1 .";
        assert_eq!(evaluate(first, "[ :first ( [ shnex:var \"no\" ] 1 ) ]"), values(&[]));
        let failing = "[ :first ( [ shnex:var \"no\" ] [ shnex:instancesOf 42 ] ) ]";
        assert_error(evaluate(first, failing), "must be an IRI");
    }

    #[test]
    fn an_argument_that_does_not_exist_has_no_nodes() {
        assert_eq!(evaluate("", "[ shnex:arg 0 ]"), values(&[]));
        assert_eq!(evaluate("", "[ shnex:arg :total ]"), values(&[]));
        let negative = TWICE.replace("shnex:arg 0", "shnex:arg -1");
        assert_eq!(evaluate(&negative, "[ :twice 21 ]"), values(&[]));
        assert_error(evaluate("", "[ shnex:arg \"0\" ]"), "integer");
    }

    #[test]
    fn a_function_can_call_itself_with_a_limit() {
        let factorial = ":factorial a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [
    shnex:if [ sparql:less-than ( [ shnex:arg 0 ] 2 ) ] ;
    shnex:then 1 ;
    shnex:else [ sparql:multiply (
      [ shnex:arg 0 ]
      [ :factorial [ sparql:subtract ( [ shnex:arg 0 ] 1 ) ] ]
    ) ] ;
  ] .";
        assert_eq!(evaluate(factorial, "[ :factorial 5 ]"), values(&["120"]));

        let endless = ":endless a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sparql:coalesce ( [ :endless () ] [ :endless () ] 1 ) ] .";
        assert_error(evaluate(endless, "[ :endless () ]"), "calls inside other calls");
    }

    #[test]
    fn a_target_cannot_call_a_function_that_reads_the_focus_node() {
        let target = |body: &str| {
            let text = format!(
                ":nodes a sh:ListParameterExpressionFunction ; sh:bodyExpression {body} .
:S a sh:NodeShape ; sh:targetNode [ :nodes () ] ."
            );
            let ir = schema(&graph(&text)).unwrap();
            let (_, shape) = ir.iter().next().unwrap();
            let crate::types::Target::Node(expr) = &shape.targets()[0] else {
                panic!("not a target node");
            };
            expr.reads_focus(&ir)
        };
        assert!(!target("[ shnex:instancesOf :C ]"));
        assert!(target("[ shnex:pathValues :p ]"));
    }

    #[test]
    fn a_shape_depends_on_the_shapes_of_the_functions_that_it_calls() {
        let shapes = ":f a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ shnex:exists [ shnex:filterShape :S ; shnex:nodes [ shnex:pathValues :p ] ] ] .
:S a sh:NodeShape ; sh:expression [ :f () ] .";
        let error = schema(&graph(shapes)).unwrap_err();
        assert!(error.contains("cycle"), "{error}");
    }

    #[test]
    fn a_schema_keeps_its_functions_when_it_is_written() {
        let functions = format!("{TWICE}\n{TOTAL}");
        let text = format!(
            "{functions}\n:S a sh:NodeShape ;
  sh:expression [ sparql:equals ( [ :twice ( 2 ) ] [ :total ( 1 2 ) ; :start 1 ] ) ] ."
        );
        let ir = schema(&graph(&text)).unwrap();
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(&ir).unwrap();
        let mut turtle = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut turtle).unwrap();
        let written = String::from_utf8(turtle).unwrap();

        let calls = "\n:test :expression [ shnex:concat ( [ :twice 21 ] [ :total ( 1 2 ) ; :start 10 ] ) ] .";
        // The calls are read with the functions that were written
        let text = written + calls;
        let again = OxigraphInMemory::from_str(
            &format!("{PREFIXES}{text}"),
            &RDFFormat::Turtle,
            None,
            &ReaderMode::Strict,
        )
        .unwrap();
        assert_eq!(evaluate_in(again), values(&["42", "13"]));
    }
}

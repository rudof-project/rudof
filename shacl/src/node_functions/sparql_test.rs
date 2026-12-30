//! The rules of the calls from SPARQL that the test suite of the W3C does not cover.

#[cfg(all(feature = "sparql", not(target_family = "wasm")))]
#[cfg(test)]
mod tests {
    use crate::ir::IRSchema;
    use crate::rdf::ShaclParser;
    use crate::rules::infer;
    use crate::validator::processor::{DataValidation, EndpointValidation, ShaclProcessor};
    use crate::validator::{ShaclConfig, ShaclValidationMode};
    use prefixmap::PrefixMap;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;
    use sparql_service::RdfData;

    const FUNCTIONS: &str = r#"
: a sh:ShapesGraph ; sh:declare [ sh:prefix "" ; sh:namespace "http://example.org/" ] .

:greet a sh:ListParameterExpressionFunction ;
  sh:parameter [ sh:path shnex:arg0 ] , [ sh:path shnex:arg1 ; sh:optional true ] ;
  sh:bodyExpression [ sh:sparqlExpr "CONCAT(COALESCE($arg1, 'Hello'), ' ', $arg0)" ] .

:twice a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sparql:multiply ( [ shnex:arg 0 ] 2 ) ] .

:fourTimes a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sh:sparqlExpr ":twice(:twice($arg0))" ] .

:friends a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sh:select "SELECT (COUNT(?f) AS ?n) { $arg0 :knows ?f }" ] .

:me a sh:ListParameterExpressionFunction ; sh:bodyExpression [ sh:sparqlExpr "$this" ] .

:popular a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ shnex:count [ shnex:nodesMatching [ sh:class :Person ; sh:property [ sh:path [ sh:inversePath :knows ] ; sh:minCount 1 ] ] ] ] .

:down a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sh:sparqlExpr "IF($arg0 = 0, 'end', :down($arg0 - 1))" ] .

:tree a sh:ListParameterExpressionFunction ;
  sh:bodyExpression [ sh:sparqlExpr "COALESCE(:tree($arg0), 1) + COALESCE(:tree($arg0), 1)" ] .
"#;

    const DATA: &str = ":a a :Person ; :knows :b , :c ; :nick _:n . :b a :Person . :c a :Person .";

    fn read(text: &str) -> RdfData {
        let text = format!(
            "PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
PREFIX sparql: <http://www.w3.org/ns/sparql#>
{text}"
        );
        RdfData::from_str(&text, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
    }

    fn compile(shapes: &str) -> IRSchema {
        let shapes = read(&format!("{FUNCTIONS}{shapes}"));
        ShaclParser::new(shapes).parse().unwrap().try_into().unwrap()
    }

    /// The number of results. The two engines give the same one.
    fn results(constraint: &str) -> usize {
        let schema = compile(&format!(":S sh:targetNode :a ; {constraint} ."));
        let [native, sparql] = [ShaclValidationMode::Native, ShaclValidationMode::Sparql].map(|mode| {
            let mut validator: DataValidation = read(DATA).into();
            let report = validator.validate(&schema, &mode, &ShaclConfig::default());
            report.unwrap_or_else(|e| panic!("{constraint}: {e}")).results().len()
        });
        assert_eq!(native, sparql, "{constraint}");
        native
    }

    /// Whether the condition of a query is true for `:a`.
    fn holds(condition: &str) -> bool {
        results(&format!("sh:sparql [ sh:select \"SELECT $this {{ {condition} }}\" ]")) == 1
    }

    #[test]
    fn a_query_calls_the_functions_of_the_shapes_graph() {
        for condition in [
            "FILTER (:fourTimes(3) = 12)",
            "FILTER (:friends($this) = 2)",
            "$this :knows ?f FILTER (?f = :b && :friends(?f) = 0)",
            "FILTER (:popular() = 2)",
            "FILTER (:down(3) = 'end')",
            // There is no focus node in a query
            "FILTER (:me() = :me)",
        ] {
            assert!(holds(condition), "{condition}");
        }
    }

    #[test]
    fn an_optional_argument_can_be_unbound() {
        for (call, value) in [
            (":greet('Bob')", "Hello Bob"),
            (":greet('Bob', 'Hi')", "Hi Bob"),
            (":greet('Bob', ?none)", "Hello Bob"),
            (":greet('Bob', 1/0)", "Hello Bob"),
        ] {
            assert!(holds(&format!("FILTER ({call} = '{value}')")), "{call}");
        }
        assert!(holds("BIND (:greet(?none, 'Hi') AS ?v) FILTER (!bound(?v))"));
        // A blank node is not an unbound argument
        assert!(holds(
            "$this :nick ?n BIND (:greet('Bob', ?n) AS ?v) FILTER (!bound(?v))"
        ));
    }

    #[test]
    fn a_function_without_an_end_is_an_error() {
        assert!(holds("BIND (:down(-1) AS ?v) FILTER (!bound(?v))"));
        // This one makes two calls in each call
        assert!(holds("FILTER (:tree(1) > 0)"));
    }

    #[test]
    fn all_the_queries_can_call_functions() {
        let component = ":atLeast 3 . :C a sh:ConstraintComponent ; sh:parameter [ sh:path :atLeast ] ;
          sh:validator [ sh:ask \"ASK { FILTER (:friends($value) >= $atLeast) }\" ]";
        assert_eq!(results(component), 1);
        assert_eq!(results("sh:expression [ sh:sparqlExpr \":friends($this) = 3\" ]"), 1);
        assert_eq!(
            results("sh:expression [ sh:select \"SELECT ?ok { BIND (:friends($this) = 2 AS ?ok) }\" ]"),
            0
        );
    }

    #[test]
    fn a_rule_can_call_functions() {
        let rule = "sh:construct \"CONSTRUCT { $this :friends ?n } WHERE { $this a ?t BIND (:friends($this) AS ?n) }\"";
        let schema = compile(&format!(
            ":S sh:targetClass :Person ; sh:rule [ a sh:SPARQLRule ; {rule} ] ."
        ));
        assert_eq!(infer(&schema, &read(DATA)).unwrap().len(), 3);
    }

    /// The error is before the queries, so there are no requests.
    #[test]
    fn an_endpoint_cannot_call_functions() {
        for (expression, function) in [
            ("sh:sparqlExpr \":friends($this) = 2\"", Some("friends")),
            // The body of this function has a query that calls another function
            (":fourTimes ( 1 )", Some("twice")),
            (":twice ( 1 )", None),
        ] {
            let schema = compile(&format!(":S sh:targetNode :a ; sh:expression [ {expression} ] ."));
            let function = function.map(|name| format!("http://example.org/{name}"));
            let called = schema.function_called_in_query().map(ToString::to_string);
            assert_eq!(called, function, "{expression}");
            let Some(function) = function else { continue };
            let mut validator = EndpointValidation::new("http://localhost:1/", &PrefixMap::new()).unwrap();
            let result = validator.validate(&schema, &ShaclValidationMode::Native, &ShaclConfig::default());
            let error = result.unwrap_err().to_string();
            assert!(error.contains(&function), "{expression}: {error}");
        }
    }
}

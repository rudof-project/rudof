//! The rules of the custom constraint components that the test suite of the W3C does not cover.

#[cfg(all(feature = "sparql", not(target_family = "wasm")))]
#[cfg(test)]
mod tests {
    use crate::ir::IRSchema;
    use crate::rdf::{ShaclParser, ShaclWriter};
    use crate::validator::processor::{DataValidation, ShaclProcessor};
    use crate::validator::{ShaclConfig, ShaclValidationMode};
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use sparql_service::RdfData;

    const PREFIXES: &str = "PREFIX : <http://example.org/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
";

    /// The text of a value has some characters at most.
    const MAX_CHARS: &str = r#":MaxChars a sh:ConstraintComponent ;
  sh:parameter [ sh:path :maxChars ] ;
  sh:validator [ sh:message "{$value} has more than {?maxChars}" ;
    sh:ask "ASK { FILTER (strlen(str($value)) <= $maxChars) }" ] .
"#;

    /// The values are between two numbers. The second one is optional.
    const BETWEEN: &str = r#":Between a sh:ConstraintComponent ;
  sh:parameter [ sh:path :from ] , [ sh:path :to ; sh:optional true ] ;
  sh:message "Out of range" ;
  sh:validator [ sh:ask "ASK { FILTER ($value >= $from && (!bound($to) || $value <= $to)) }" ] .
"#;

    /// Each result as its focus node, component, value and message.
    fn results(shapes: &str, data: &str) -> Result<Vec<String>, String> {
        let shapes = RdfData::from_str(
            &format!("{PREFIXES}{shapes}"),
            &RDFFormat::Turtle,
            None,
            &ReaderMode::Strict,
        );
        let ast = ShaclParser::new(shapes.map_err(|e| e.to_string())?)
            .parse()
            .map_err(|e| e.to_string())?;
        validate(&IRSchema::compile(&ast).map_err(|e| e.to_string())?, data)
    }

    /// The two engines give the same results.
    fn validate(schema: &IRSchema, data: &str) -> Result<Vec<String>, String> {
        let data = format!("{PREFIXES}{data}");
        let data =
            RdfData::from_str(&data, &RDFFormat::Turtle, None, &ReaderMode::Strict).map_err(|e| e.to_string())?;
        let native = validate_with(schema, data.clone(), &ShaclValidationMode::Native);
        assert_eq!(native, validate_with(schema, data, &ShaclValidationMode::Sparql));
        native
    }

    fn validate_with(schema: &IRSchema, data: RdfData, mode: &ShaclValidationMode) -> Result<Vec<String>, String> {
        let mut validator: DataValidation = data.into();
        let report = validator
            .validate(schema, mode, &ShaclConfig::default())
            .map_err(|e| e.to_string())?;
        let short = |text: String| text.replace("http://example.org/", ":").replace("^^xsd:integer", "");
        let mut results: Vec<_> = report
            .results()
            .iter()
            .map(|r| {
                let value = r.value().map(ToString::to_string).unwrap_or_default();
                let (focus, component) = (r.focus_node(), r.constraint_component());
                short(format!("{focus} {component} {value} {}", r.message()))
            })
            .collect();
        results.sort();
        Ok(results)
    }

    fn results_of(shapes: &str, data: &str) -> Vec<String> {
        results(shapes, data).unwrap_or_else(|e| panic!("{e}"))
    }

    fn assert_error(shapes: &str, expected: &str) {
        let error = results(shapes, ":n :p 1 .").unwrap_err();
        assert!(error.contains(expected), "{shapes}: {error}");
    }

    #[test]
    fn the_values_of_the_only_parameter_are_different_constraints() {
        let shapes = format!("{MAX_CHARS} :S sh:targetNode :n ; sh:property [ sh:path :p ; :maxChars 2 , 4 ] .");
        assert_eq!(
            results_of(&shapes, r#":n :p "abc" , "abcde" , "a" ."#),
            vec![
                r#":n :MaxChars "abc" "abc has more than 2""#,
                r#":n :MaxChars "abcde" "abcde has more than 2""#,
                r#":n :MaxChars "abcde" "abcde has more than 4""#,
            ]
        );
    }

    #[test]
    fn a_component_with_several_parameters_has_one_value_for_each() {
        let shape =
            |arguments: &str| format!("{BETWEEN} :S sh:targetNode :n ; sh:property [ sh:path :p ; {arguments} ] .");
        let data = ":n :p 1 , 5 , 9 .";
        let nine = r#":n :Between "9" "Out of range""#;
        let one = r#":n :Between "1" "Out of range""#;
        assert_eq!(results_of(&shape(":from 2 ; :to 6"), data), vec![one, nine]);
        assert_eq!(results_of(&shape(":from 2"), data), vec![one]);
        // There is no constraint without the mandatory parameter
        assert!(results_of(&shape(":to 6"), data).is_empty());
        assert_error(
            &shape(":from 1 , 2"),
            "more than one value for the parameter http://example.org/from",
        );
    }

    #[test]
    fn two_components_can_have_the_same_parameter() {
        let other = r#":Digits a sh:ConstraintComponent ; sh:parameter [ sh:path :maxChars ] ;
  sh:validator [ sh:ask "ASK { FILTER (isNumeric($value)) }" ] ."#;
        let shapes = format!(
            "{MAX_CHARS}{other} :S sh:targetNode :n ; sh:property [ sh:path :p ; :maxChars 2 {{| sh:message \"M\" |}} , 4 ] ."
        );
        assert_eq!(
            results_of(&shapes, r#":n :p "abc" ."#),
            vec![
                r#":n :Digits "abc" "M""#,
                r#":n :Digits "abc" "The value does not conform to :Digits""#,
                r#":n :MaxChars "abc" "M""#,
            ]
        );
    }

    #[test]
    fn the_validator_depends_on_the_type_of_shape() {
        let component = |validators: &str| {
            format!(
                ":C a sh:ConstraintComponent ; sh:parameter [ sh:path :c ] ; {validators} .
:S sh:targetNode :n ; :c true ; sh:property [ sh:path :p ; :c true ] ."
            )
        };
        let select = |property: &str, message: &str| {
            format!(r#"sh:{property} [ sh:message "{message}" ; sh:select "SELECT $this {{ }}" ]"#)
        };
        let ask = r#"sh:validator [ sh:message "ask" ; sh:ask "ASK { FILTER (false) }" ]"#;
        let (node, property) = (select("nodeValidator", "node"), select("propertyValidator", "property"));
        let messages = |validators: &str| -> Vec<String> {
            let results = results_of(&component(validators), ":n :p 1 .");
            results
                .iter()
                .map(|r| r.rsplit('"').nth(1).unwrap().to_owned())
                .collect()
        };
        assert_eq!(
            messages(&format!("{node} ; {property} ; {ask}")),
            vec!["node", "property"]
        );
        assert_eq!(messages(&format!("{node} ; {ask}")), vec!["ask", "node"]);
        assert_eq!(messages(&format!("{property} ; {ask}")), vec!["ask", "property"]);
        assert_eq!(messages(ask), vec!["ask", "ask"]);
        // Without a suitable validator, there is no constraint
        assert_eq!(messages(&node), vec!["node"]);
        assert!(messages("sh:validator [ sh:jsFunctionName \"f\" ]").is_empty());
    }

    #[test]
    fn a_select_validator_reads_the_path_and_the_parameters() {
        let shapes = r#":C a sh:ConstraintComponent ; sh:parameter [ sh:path :lang ] ;
  sh:propertyValidator [ sh:message "{$this}: {?value} is not in {$lang}" ;
    sh:select "SELECT $this ?value WHERE { $this $PATH ?value FILTER (!langMatches(lang(?value), $lang)) }" ] .
:S sh:targetNode :n ; sh:property [ sh:path ( [ sh:inversePath :of ] :label ) ; :lang "en" ] ."#;
        assert_eq!(
            results_of(shapes, r#":x :of :n ; :label "uno"@es , "one"@en ."#),
            vec![r#":n :C "uno"@es ":n: uno is not in en""#]
        );
    }

    #[test]
    fn the_message_of_the_shape_is_the_last_option() {
        let shapes = |message: &str| {
            format!(
                r#":C a sh:ConstraintComponent ; sh:parameter [ sh:path :c ] {message} ;
  sh:validator [ sh:ask "ASK {{ FILTER (false) }}" ] .
:S sh:targetNode :n ; :c true ; sh:message "shape" ."#
            )
        };
        assert_eq!(results_of(&shapes(""), ":n :p 1 ."), vec![r#":n :C :n "shape""#]);
        assert_eq!(
            results_of(&shapes("; sh:message \"component\""), ":n :p 1 ."),
            vec![r#":n :C :n "component""#]
        );
    }

    #[test]
    fn blank_nodes_can_be_focus_nodes_and_values() {
        let shapes = r#":C a sh:ConstraintComponent ; sh:parameter [ sh:path :needs ] ;
  sh:nodeValidator [ sh:select "SELECT $this { FILTER NOT EXISTS { $this $needs ?any } }" ] ;
  sh:validator [ sh:ask "ASK { $value $needs ?any }" ] .
:S sh:targetClass :A ; :needs :p ; sh:property [ sh:path :q ; :needs :p ] ."#;
        let count = |data: &str| results_of(shapes, data).len();
        assert_eq!(count("[] a :A ; :p 1 ; :q [ :p 1 ] ."), 0);
        assert_eq!(count("[] a :A ; :q [ :p 1 ] ."), 1);
        assert_eq!(count("[] a :A ; :q [ :r 1 ] ."), 2);
    }

    #[test]
    fn the_constraints_work_inside_other_shapes() {
        let shapes =
            format!("{MAX_CHARS} :S sh:targetNode \"abc\" ; sh:not [ :maxChars 5 ] ; sh:node [ :maxChars 2 ] .");
        let components: Vec<_> = results_of(&shapes, "")
            .iter()
            .map(|r| r.split(' ').nth(1).unwrap().rsplit('#').next().unwrap().to_owned())
            .collect();
        assert_eq!(components, vec!["NodeConstraintComponent", "NotConstraintComponent"]);
    }

    #[test]
    fn a_node_with_a_declared_parameter_is_a_shape() {
        let shapes = format!("{PREFIXES}{MAX_CHARS} :S :maxChars 20 . :T :other 20 .");
        let graph = OxigraphInMemory::from_str(&shapes, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        let ast = ShaclParser::new(graph).parse().unwrap();
        let shapes: Vec<_> = ast.iter().map(|(id, _)| id.to_string()).collect();
        assert_eq!(shapes, vec!["http://example.org/S"]);
    }

    #[test]
    fn the_components_of_the_shacl_vocabulary_are_not_custom() {
        // Some vocabularies declare the validators of the components of SHACL Core
        let shapes = r#"sh:MinCountConstraintComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path sh:minCount ] ; sh:validator [ sh:ask "ASK { FILTER (false) }" ] .
:S sh:targetNode :n ; sh:property [ sh:path :p ; sh:minCount 1 ] ."#;
        assert!(results_of(shapes, ":n :p 1 .").is_empty());
    }

    #[test]
    fn an_ill_formed_declaration_is_an_error() {
        let component = |parameters: &str| {
            format!(":C a sh:ConstraintComponent ; sh:parameter {parameters} ; sh:validator [ sh:ask \"ASK {{}}\" ] .")
        };
        for (parameters, expected) in [
            ("[ sh:path :value ]", "the parameter name value is reserved"),
            (
                "[ sh:path :max-chars ]",
                "max-chars is not a valid name of a SPARQL variable",
            ),
            (
                "[ sh:path :a ] , [ sh:path <http://other.org/a> ]",
                "two parameters with the name a",
            ),
            ("[ sh:path :a ; sh:optional true ]", "no mandatory parameter"),
            ("[ sh:name \"a\" ]", "must have one IRI in sh:path"),
            ("[ sh:path :a , :b ]", "must have one IRI in sh:path"),
            ("[ sh:path [ sh:inversePath :a ] ]", "must have one IRI in sh:path"),
            ("[ sh:path :a ; sh:optional \"x\" ]", "Expected boolean literal"),
        ] {
            assert_error(&component(parameters), expected);
        }
        assert_error(
            "[] a sh:ConstraintComponent ; sh:parameter [ sh:path :a ] .",
            "must be an IRI",
        );
    }

    #[test]
    fn a_validator_respects_the_rules_of_prebinding() {
        let shapes = |ask: &str| {
            format!(
                ":C a sh:ConstraintComponent ; sh:parameter [ sh:path :c ] ; sh:validator [ sh:ask \"{ask}\" ] .
:S sh:targetNode :n ; :c 1 ."
            )
        };
        assert_error(&shapes("ASK { ?s ?p ?o MINUS { ?s ?p $value } }"), "MINUS");
        assert_error(&shapes("ASK { BIND (1 AS ?c) }"), "pre-bound variable $c");
        assert_error(&shapes("ASK { VALUES ?value { 1 } }"), "pre-bound variable $value");
        assert_error(&shapes("ASK { "), "pars");
        // A component that no shape uses is not an error
        assert!(results_of(&shapes("ASK { ").replace(":c 1", ":d 1"), ":n :p 1 .").is_empty());
    }

    #[test]
    fn a_solution_can_declare_a_failure() {
        assert_error(
            r#":C a sh:ConstraintComponent ; sh:parameter [ sh:path :c ] ;
  sh:nodeValidator [ sh:select "SELECT $this (true AS ?failure) { }" ] .
:S sh:targetNode :n ; :c 1 ."#,
            "failure",
        );
    }

    #[test]
    fn the_writer_keeps_the_declarations() {
        let shapes = format!(
            r#"{PREFIXES}{MAX_CHARS}{BETWEEN}
<http://example.org/> sh:declare [ sh:prefix "ex" ; sh:namespace "http://example.org/"^^xsd:anyURI ] .
:Has a sh:ConstraintComponent ; sh:parameter [ sh:path :has ] ; sh:message "has"@en ;
  sh:propertyValidator [ sh:prefixes <http://example.org/> ;
    sh:select "SELECT $this ?value {{ $this $PATH ?value FILTER NOT EXISTS {{ ?value ex:of $has }} }}" ] .
:S sh:targetNode :n ; sh:property [ sh:path :p ; :maxChars 2 , 4 ; :from 3 ; :to 7 ; :has :x ] ."#
        );
        let schema = |text: &str| {
            let graph = OxigraphInMemory::from_str(text, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
            IRSchema::compile(&ShaclParser::new(graph).parse().unwrap()).unwrap()
        };
        let before = schema(&shapes);
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(&before).unwrap();
        let mut written = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut written).unwrap();
        let after = schema(&String::from_utf8(written).unwrap());

        let data = r#":n :p 1 , 5 , "abc" , :y . :y :of :x ."#;
        let results = validate(&before, data).unwrap();
        assert_eq!(results.len(), 9, "{results:#?}");
        assert_eq!(validate(&after, data).unwrap(), results);
    }
}

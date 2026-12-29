//! Conversions between CoShaMo and rdf-config.

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use coshamo::{CoShaMo, ConversionOptions, RdfConfig2CoShaMo, coshamo2rdf_config, coshamo2shacl, coshamo2shex};
    use rdf_config::RdfConfigModel;
    use rudof_iri::IriS;

    const PREFIX_YAML: &str = "rdfs: <http://www.w3.org/2000/01/rdf-schema#>\nex: <http://example.org/>\n";

    fn read_with(options: ConversionOptions, model: &str) -> Result<CoShaMo, String> {
        let config = RdfConfigModel::from_reader(model.as_bytes(), "test".to_owned())
            .and_then(|config| config.with_prefixes(PREFIX_YAML))
            .map_err(|e| e.to_string())?;
        RdfConfig2CoShaMo::new(options)
            .with_base(Some(IriS::new_unchecked("http://example.org/")))
            .convert(&config)
            .map_err(|e| e.to_string())
    }

    fn read(model: &str) -> Result<CoShaMo, String> {
        read_with(ConversionOptions::default(), model)
    }

    fn from_yaml(shapes: &str) -> CoShaMo {
        let prefixes = "prefixes:
  ex: http://example.org/
  rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns#
  rdfs: http://www.w3.org/2000/01/rdf-schema#
  skos: http://www.w3.org/2004/02/skos/core#
  xsd: http://www.w3.org/2001/XMLSchema#
";
        CoShaMo::from_yaml(&format!("{prefixes}{shapes}")).unwrap()
    }

    fn write(coshamo: &CoShaMo) -> String {
        coshamo2rdf_config(coshamo).unwrap().model().unwrap().to_string()
    }

    fn short(text: impl ToString) -> String {
        text.to_string()
            .replace("http://example.org/", ":")
            .replace("http://www.w3.org/2001/XMLSchema#", "xsd:")
            .replace("http://www.w3.org/1999/02/22-rdf-syntax-ns#", "rdf:")
    }

    /// The property `ex:p` of a subject with these lines.
    fn property(lines: &str) -> Result<String, String> {
        let coshamo = read(&format!("- S:\n{lines}\n- Other:\n  - a: ex:Other\n- Another: []\n"))?;
        let shape = coshamo.shapes().first().unwrap().1;
        Ok(short(shape.properties().first().unwrap().1))
    }

    #[test]
    fn the_examples_give_the_constraints() {
        for (example, expected) in [
            ("", "_"),
            ("text", "xsd:string"),
            ("'http://example.org/a'", "xsd:string"),
            ("undeclared:a", "xsd:string"),
            ("ex:a", "nodekind(IRI)"),
            ("<http://example.org/a>", "nodekind(IRI)"),
            // The IRI of a prefix
            ("ex", "nodekind(IRI)"),
            ("42", "xsd:integer"),
            ("1.5", "xsd:float"),
            ("true", "xsd:boolean"),
            ("2020-05-21", "xsd:date"),
            ("'2020-05-21'", "xsd:string"),
            ("2020-05-21T10:00:00Z", "xsd:dateTime"),
            ("2020-05-21 10:00:00 +09:00", "xsd:dateTime"),
            ("'\"hoge\"@en'", "rdf:langString"),
            ("'\"123\"^^xsd:decimal'", "xsd:decimal"),
            ("'\"123\"^^ex:type'", ":type"),
            ("'\"123\"^^<http://example.org/type>'", ":type"),
            ("[]", "nodekind(BNode)"),
            ("Other", "@:Other"),
            ("[Other, Another]", "@:Other OR @:Another"),
            ("[1, 2, text]", "xsd:integer OR xsd:string"),
        ] {
            let found = property(&format!("  - ex:p:\n    - p: {example}")).unwrap();
            assert_eq!(found, format!("{expected} 1"), "{example}");
        }
    }

    #[test]
    fn cardinalities() {
        for (suffix, expected) in [
            ("", "1"),
            ("?", "0..1"),
            ("*", "0..*"),
            ("+", "1..*"),
            ("{2}", "2"),
            ("{2,5}", "2..5"),
        ] {
            let found = property(&format!("  - ex:p{suffix}:\n    - p: 1")).unwrap();
            assert_eq!(found, format!("xsd:integer {expected}"));
        }
    }

    #[test]
    fn several_objects_are_alternatives() {
        // Each object has at most one value if there is no suffix
        let objects = ":\n    - a: 1\n    - b: Other";
        assert_eq!(
            property(&format!("  - ex:p{objects}")).unwrap(),
            "xsd:integer OR @:Other 1..2"
        );
        assert_eq!(
            property(&format!("  - ex:p+{objects}")).unwrap(),
            "xsd:integer OR @:Other 1..*"
        );
    }

    #[test]
    fn blank_nodes_are_nested_shapes() {
        let found =
            property("  - ex:p?:\n    - []:\n      - a: ex:Part\n      - ex:start:\n        - start: 1").unwrap();
        assert_eq!(
            found,
            "nodekind(BNode) AND { rdf:type [ :Part ] 1 ; :start xsd:integer 1 } 0..1"
        );
    }

    #[test]
    fn the_types_are_values() {
        for (types, expected) in [
            ("  - a: ex:A", "[ :A ] 1"),
            ("  - rdf:type:\n    - ex:A", "[ :A ] 1"),
            (
                "  - <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>:\n    - ex:A",
                "[ :A ] 1",
            ),
            ("  - a:\n    - ex:A\n    - ex:B", "[ :A :B ] 1..2"),
            ("  - a: ex:A\n  - a: ex:B", "[ :A :B ] 1..2"),
            ("  - a:\n    - type: ex:A", "[ :A ] 1"),
            ("  - a+:\n    - ex:A\n    - ex:B", "[ :A :B ] 1..*"),
            ("  - a?: ex:A", "[ :A ] 0..1"),
        ] {
            assert_eq!(property(types).unwrap(), expected, "{types}");
        }
    }

    #[test]
    fn a_class_of_only_one_subject_is_its_target() {
        let coshamo = read(
            "- A:\n  - a: [ex:A, ex:Concept]\n- B:\n  - a: ex:B\n  - a: ex:Concept\n- C:\n  - ex:p:\n    - []:\n      - a: ex:C\n",
        )
        .unwrap();
        let targets: Vec<_> = coshamo
            .shapes()
            .values()
            .map(|shape| shape.target_classes().iter().map(short).collect::<Vec<_>>())
            .collect();
        assert_eq!(targets, [vec![":A"], vec![":B"], vec![]]);
    }

    #[test]
    fn repeated_predicates_have_their_own_triples() {
        let coshamo = read("- S:\n  - ex:p:\n    - a: 1\n  - ex:p*:\n    - b: ex:b\n").unwrap();
        let shape = coshamo.shapes().first().unwrap().1;
        assert!(shape.properties().is_empty());
        assert_eq!(shape.expressions().len(), 1);
        coshamo2shex(&coshamo).unwrap();
        assert_eq!(
            write(&coshamo).matches("ex:p").count(),
            2,
            "both constraints are in the result"
        );
    }

    #[test]
    fn repeated_predicates_without_limits_are_alternatives() {
        let coshamo = read("- S:\n  - ex:p*:\n    - a: 1\n  - ex:q: 1\n  - ex:p*:\n    - b: ex:b\n").unwrap();
        let shape = coshamo.shapes().first().unwrap().1;
        let properties: Vec<_> = shape
            .properties()
            .iter()
            .map(|(p, c)| short(format!("{p} {c}")))
            .collect();
        assert_eq!(properties, [":p xsd:integer OR nodekind(IRI) 0..*", ":q xsd:integer 1"]);
        assert!(shape.expressions().is_empty());
        coshamo2shacl(&coshamo).unwrap();
    }

    #[test]
    fn keeps_the_names_and_the_examples() {
        let coshamo = read("- S ex:s1 <http://example.org/s2>:\n  - ex:p:\n    - name: [1, 2]\n").unwrap();
        let expected = from_yaml(
            "shapes:
  ex:S:
    annotations: { skos:example: [ex:s1, ex:s2] }
    properties:
      ex:p: { datatype: xsd:integer, label: name, annotations: { skos:example: [1, 2] } }
",
        );
        let shapes = |coshamo: &CoShaMo| coshamo.to_yaml().split_once("shapes:").unwrap().1.to_owned();
        assert_eq!(
            shapes(&coshamo).replace("<http://www.w3.org/2004/02/skos/core#example>", "skos:example"),
            shapes(&expected)
        );
    }

    /// Two objects with the same node kind are one constraint with two names and two examples.
    #[test]
    fn pairs_the_names_with_the_examples() {
        let model = "- S:\n    - ex:p{1,2}:\n        - gene: ex:g1\n        - protein: ex:p1\n";
        assert_eq!(write(&read(model).unwrap()), model);
        // Here nobody knows the name of each example
        let model = "- S:\n    - ex:p{1,2}:\n        - gene:\n            - ex:g1\n            - ex:g2\n        - protein: ex:p1\n";
        let written = write(&read(model).unwrap());
        assert!(!written.contains("protein"), "{written}");
    }

    #[test]
    fn unresolved_names_are_errors() {
        let error = read("- S:\n  - no:p:\n    - p: 1\n").unwrap_err();
        assert!(error.starts_with("Cannot resolve no:p, in the subject S"), "{error}");
        let error = read("- S:\n  - a: no:C\n").unwrap_err();
        assert!(error.starts_with("Cannot resolve no:C, in the subject S"), "{error}");
        // The examples are not constraints
        assert!(read("- S no:s:\n  - ex:p:\n    - p: <not an IRI>\n").is_ok());
    }

    #[test]
    fn can_ignore_the_value_constraints() {
        let options = ConversionOptions::new().with_ignore_value_constraints(true);
        let coshamo = read_with(options, "- S:\n  - ex:p?:\n    - p: 1\n").unwrap();
        assert_eq!(coshamo.shapes()[0].properties()[0].to_string(), "_ 0..1");
    }

    /// Two trips give the same document.
    const ROUND_TRIP: &str = r#"- Entry ex:entry1 ex:entry2:
    - a: ex:Entry
    - rdfs:label:
        - label: some text
    - ex:name*:
        - name: '"hoge"@en'
    - ex:code:
        - code: '"ex:a"^^xsd:string'
    - ex:size?:
        - size: 1.5
    - ex:mass:
        - mass: '"1.5"^^xsd:decimal'
    - ex:created:
        - created: 2020-05-21
    - ex:day:
        - day: "2020-05-22"
    - ex:open:
        - is_open: true
    - ex:unknown:
        - unknown:
    - ex:link{2,5}:
        - link:
            - ex:a
            - <http://a.example/b>
    - ex:other+:
        - other: OtherEntry
    - ex:part{2}:
        - []:
            - a: ex:Part
            - ex:start:
                - start: 1
- OtherEntry []:
    - a:
        - ex:Other
        - ex:Thing
    - ex:node:
        - []: []
"#;

    #[test]
    fn round_trip() {
        let coshamo = read(ROUND_TRIP).unwrap();
        assert_eq!(write(&coshamo), ROUND_TRIP);
        let config = coshamo2rdf_config(&coshamo).unwrap();
        assert!(config.prefix_yaml().contains("ex: <http://example.org/>\n"));
        // The model survives YAML and SHACL too
        assert_eq!(write(&CoShaMo::from_yaml(&coshamo.to_yaml()).unwrap()), ROUND_TRIP);
        coshamo2shacl(&coshamo).unwrap();
        coshamo2shex(&coshamo).unwrap();
    }

    #[test]
    fn writes_names_and_examples_if_the_model_has_none() {
        let coshamo = from_yaml(
            "shapes:
  ex:person-shape:
    targetClass: ex:Person
    properties:
      ex:birthDate: { datatype: xsd:date, card: 0..1 }
      ex:homePage: { nodeKind: IRI, label: Home page, card: 0..* }
      ex:worksFor: { or: [ { shape: ex:Company }, { datatype: xsd:string } ], card: 1..* }
      ex:height: { datatype: ex:metres }
  ex:Company:
    properties:
      ex:birthDate: { datatype: xsd:gYear }
      ex:legalName: { datatype: rdf:langString }
",
        );
        let expected = r#"- PersonShape:
    - a: ex:Person
    - ex:birthDate?:
        - birth_date: 2020-01-01
    - ex:homePage*:
        - home_page: <http://example.org/example>
    - ex:worksFor+:
        - company: Company
        - works_for: text
    - ex:height:
        - height: '"text"^^ex:metres'
- Company:
    - ex:birthDate:
        - company_birth_date: '"2020"^^xsd:gYear'
    - ex:legalName:
        - legal_name: '"text"@en'
"#;
        assert_eq!(write(&coshamo), expected);
    }

    #[test]
    fn obstacles() {
        for (shape, expected) in [
            ("closed: true", "CLOSED"),
            ("extends: ex:T", "EXTENDS"),
            ("nodeKind: IRI", "a constraint on the focus node: nodekind(IRI)"),
            (
                "properties: { ex:p: { values: [1, 2] } }",
                "the constraint [ 1 2 ], in :p. An example value is not a constraint",
            ),
            (
                "properties: { ex:p: { class: ex:C } }",
                "the constraint class(:C), in :p. An example value is not a constraint",
            ),
            (
                "properties: { ex:p: { datatype: xsd:string, minLength: 2 } }",
                "the constraint xsd:string AND MINLENGTH 2, in :p. An example value is not a constraint",
            ),
            (
                "properties: { ex:p: { nodeKind: Literal } }",
                "the constraint nodekind(Literal), in :p. An example value is not a constraint",
            ),
            ("properties: { ^ex:p: {} }", "an inverse path, in ^:p"),
            ("properties: { ex:p/ex:q: {} }", "a property path, in <:p>/<:q>"),
            (
                "properties: { ex:p: { uniqueLang: true } }",
                "the constraint uniqueLang, in :p",
            ),
            (
                "properties: { ex:p: { shape: ex:No } }",
                "a reference to :No, which is not in the model, in :p",
            ),
            (
                "properties: { rdf:type: { nodeKind: IRI } }",
                "a constraint on rdf:type that is not a list of classes: nodekind(IRI)",
            ),
            (
                "targetClass: ex:C, properties: { rdf:type: { values: [ex:D] } }",
                "the target class :C, which is not in the values of rdf:type",
            ),
            (
                "expressions: [ { oneOf: [ { ex:p: {} }, { ex:q: {} } ] } ]",
                "alternatives or a group with a cardinality: (:p _ 1 | :q _ 1) 1",
            ),
            (
                "properties: { nonAsserted ex:p: {} }",
                "the non-asserted triples, in nonAsserted <:p>",
            ),
            (
                "properties: { ex:p: { reifiers: { nodeKind: IRI } } }",
                "a constraint on the reifiers of the triples, in :p",
            ),
        ] {
            let coshamo = from_yaml(&format!("shapes: {{ ex:S: {{ {shape} }}, ex:T: {{}} }}"));
            let found = coshamo.rdf_config_obstacles();
            let found: Vec<_> = found.iter().map(|obstacle| short(&obstacle.reason)).collect();
            assert_eq!(found, [expected]);
            let error = short(coshamo2rdf_config(&coshamo).unwrap_err());
            assert!(
                error.starts_with("The model has no conversion to rdf-config: :S has "),
                "{error}"
            );
        }
    }
}

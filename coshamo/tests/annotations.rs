//! Annotations, `extends` and the order of the properties survive the conversions.

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use coshamo::{CoShaMo, ConversionOptions, ShEx2CoShaMo, Shacl2CoShaMo, coshamo2shacl, coshamo2shex};
    use rudof_iri::IriS;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use shacl::ir::IRSchema;
    use shacl::rdf::ShaclWriter;
    use shex_ast::{Schema, ShExFormatter, ShExParser};

    const ANNOTATED: &str = r#"prefixes:
  ex: http://example.org/
  rdfs: http://www.w3.org/2000/01/rdf-schema#
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    label: Person
    comment: "A person, dead or alive"
    nodeKind: IRI
    properties:
      ex:name: { datatype: xsd:string, label: ['"Name"@en', '"Nombre"@es'], comment: "Their name" }
      ex:age: { card: 0..1, label: Age, annotations: { ex:rank: 2, ex:seeAlso: [ex:a, '"b"'] } }
"#;

    fn from_yaml(source: &str) -> CoShaMo {
        CoShaMo::from_yaml(source).unwrap()
    }

    fn shex(source: &str) -> Schema {
        let prefixes = "prefix : <http://example.org/>\nprefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>\n";
        let source = format!("{prefixes}{source}");
        ShExParser::parse(&source, None, &IriS::new_unchecked("http://a.example/s")).unwrap()
    }

    fn from_shex(source: &str) -> CoShaMo {
        ShEx2CoShaMo::default().convert(&shex(source)).unwrap()
    }

    fn to_shexc(coshamo: &CoShaMo) -> String {
        let schema = coshamo2shex(coshamo).unwrap();
        ShExFormatter::default().without_colors().format_schema(&schema)
    }

    fn to_turtle(coshamo: &CoShaMo) -> String {
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(&coshamo2shacl(coshamo).unwrap()).unwrap();
        let mut turtle = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut turtle).unwrap();
        String::from_utf8(turtle).unwrap()
    }

    fn from_turtle(turtle: &str) -> CoShaMo {
        let schema = IRSchema::from_str(turtle, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        Shacl2CoShaMo::default().convert(&schema).unwrap()
    }

    #[test]
    fn yaml_keeps_the_annotations() {
        let coshamo = from_yaml(ANNOTATED);
        let person = &coshamo.shapes()[0];
        assert_eq!(person.annotations().label(), Some("Person"));
        assert_eq!(person.annotations().comment(), Some("A person, dead or alive"));
        assert_eq!(person.properties()[0].annotations().label(), Some("Name"));
        assert_eq!(person.properties()[1].annotations().iter().count(), 4);
        assert_eq!(coshamo.to_yaml(), ANNOTATED);
    }

    #[test]
    fn shex_keeps_the_annotations() {
        let coshamo = from_yaml(ANNOTATED);
        let shexc = to_shexc(&coshamo);
        let schema = ShExParser::parse(&shexc, None, &IriS::new_unchecked("http://a.example/s")).unwrap();
        let again = ShEx2CoShaMo::default().convert(&schema).unwrap();
        assert_eq!(again.to_yaml(), ANNOTATED, "{shexc}");
    }

    #[test]
    fn shacl_keeps_labels_and_comments() {
        let turtle = to_turtle(&from_yaml(ANNOTATED));
        let again = from_turtle(&turtle);
        let person = &again.shapes()[0];
        assert_eq!(person.annotations().label(), Some("Person"), "{turtle}");
        assert_eq!(person.annotations().comment(), Some("A person, dead or alive"));
        let mut labels: Vec<_> = person
            .properties()
            .values()
            .flat_map(|p| p.annotations().iter().map(|(_, value)| value.to_string()))
            .collect();
        labels.sort();
        assert_eq!(labels, ["\"Age\"", "\"Name\"@en", "\"Nombre\"@es", "\"Their name\""]);
    }

    #[test]
    fn annotations_are_not_constraints() {
        let coshamo = from_shex(":S { :p . // rdfs:label \"a\" ; :p . // rdfs:comment \"b\" }");
        let property = &coshamo.shapes()[0].properties()[0];
        assert_eq!(property.cardinality().to_string(), "2");
        assert_eq!(property.annotations().label(), Some("a"));
        assert_eq!(property.annotations().comment(), Some("b"));
        assert_eq!(coshamo.shapes(), from_shex(":S { :p . {2} }").shapes());
    }

    #[test]
    fn annotations_of_groups_are_not_supported() {
        let schema = shex(":S { ( :p . | :q . ) // rdfs:label \"a\" }");
        let error = ShEx2CoShaMo::default().convert(&schema).unwrap_err().to_string();
        assert!(error.contains("ShEx annotations"), "{error}");
        let options = ConversionOptions::new().with_conformance_only(true);
        ShEx2CoShaMo::new(options).convert(&schema).unwrap();
    }

    #[test]
    fn the_order_of_the_properties_is_kept() {
        let coshamo = from_shex(":S { :z . ; :b . ; ( :y . | :x . ) ; :a . ; :b . }");
        let paths: Vec<_> = coshamo.shapes()[0]
            .properties()
            .keys()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            paths,
            ["http://example.org/z", "http://example.org/b", "http://example.org/a"]
        );
    }

    #[test]
    fn extends_round_trips() {
        let coshamo = from_shex(":P { :p . } :Q { :q . } :S EXTENDS @:P EXTENDS @:Q { :s . }");
        let yaml = coshamo.to_yaml();
        assert!(yaml.contains("  \":S\":\n    extends: [\":P\", \":Q\"]\n"), "{yaml}");
        assert_eq!(from_yaml(&yaml).shapes(), coshamo.shapes());
        let shexc = to_shexc(&coshamo);
        assert!(shexc.contains("EXTENDS"), "{shexc}");
        let schema = ShExParser::parse(&shexc, None, &IriS::new_unchecked("http://a.example/s")).unwrap();
        let again = ShEx2CoShaMo::default().convert(&schema).unwrap();
        assert_eq!(again.shapes(), coshamo.shapes());
    }

    #[test]
    fn extends_is_a_conjunction_in_shacl_if_the_paths_are_different() {
        let coshamo = from_shex(":P { :p . } :Q EXTENDS @:P { :q . } :S EXTENDS @:Q { :s . }");
        let expected = from_shex(":P { :p . } :Q @:P AND { :q . } :S @:Q AND { :s . }");
        assert_eq!(from_turtle(&to_turtle(&coshamo)).shapes(), expected.shapes());
    }

    /// These schemas have a meaning in ShEx that the model does not have.
    #[test]
    fn some_extended_shapes_are_not_supported() {
        for (schema, reason) in [
            (":P EXTRA :p { :p IRI } :S EXTENDS @:P { :s . }", "a shape with EXTRA"),
            (":P { :p IRI } :S EXTRA :p EXTENDS @:P { :s . }", "EXTRA predicate"),
            (
                ":P @:Q AND { :p IRI } :Q { :q . } :S EXTENDS @:P { :s . }",
                "other shapes",
            ),
        ] {
            let error = ShEx2CoShaMo::default().convert(&shex(schema)).unwrap_err().to_string();
            assert!(error.contains(reason), "{schema}: {error}");
        }
    }

    #[test]
    fn extended_shapes_are_written_without_extra() {
        let coshamo = from_shex(":P { :p IRI ; :p NOT IRI * }");
        assert!(to_shexc(&coshamo).contains("EXTRA"));
        let coshamo = from_shex(":P { :p IRI ; :p NOT IRI * } :S EXTENDS @:P { :s . }");
        assert!(!to_shexc(&coshamo).contains("EXTRA"));
    }

    #[test]
    fn extends_is_an_obstacle_for_shacl_if_it_is_additive() {
        for (schema, reason) in [
            (
                ":P { :p . } :Q EXTENDS @:P { :q . } :S EXTENDS @:Q { :p . }",
                "same predicate",
            ),
            (
                ":P { :p . } :Q { :p . } :S EXTENDS @:P EXTENDS @:Q {}",
                "same predicate",
            ),
            (":P { :p . } :S EXTENDS @:P CLOSED { :s . }", "closed"),
            (":P CLOSED { :p . } :S EXTENDS @:P { :s . }", "closed"),
        ] {
            let obstacles = from_shex(schema).shacl_obstacles();
            assert!(
                obstacles
                    .iter()
                    .any(|o| o.reason.contains("EXTENDS") && o.reason.contains(reason)),
                "{schema}: {obstacles:?}"
            );
        }
    }
}

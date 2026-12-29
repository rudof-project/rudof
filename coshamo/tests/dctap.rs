//! Conversions between CoShaMo and DCTAP.

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use coshamo::{CoShaMo, ConversionOptions, Dctap2CoShaMo, coshamo2dctap};
    use dctap::{DCTap, TapConfig};
    use prefixmap::PrefixMap;
    use rudof_iri::IriS;

    const PREFIXES: &str = "prefixes:
  ex: http://example.org/
  rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns#
  xsd: http://www.w3.org/2001/XMLSchema#
";

    fn from_yaml(shapes: &str) -> CoShaMo {
        CoShaMo::from_yaml(&format!("{PREFIXES}{shapes}")).unwrap()
    }

    fn from_csv(csv: &str) -> Result<CoShaMo, String> {
        read_csv(csv, ConversionOptions::default(), from_yaml("shapes: {}").prefixmap())
    }

    fn read_csv(csv: &str, options: ConversionOptions, prefixmap: &PrefixMap) -> Result<CoShaMo, String> {
        let tap = DCTap::from_reader(csv.as_bytes(), &TapConfig::default()).map_err(|e| e.to_string())?;
        Dctap2CoShaMo::new(options)
            .with_base(Some(IriS::new_unchecked("http://example.org/")))
            .with_prefixmap(prefixmap.clone())
            .convert(&tap)
            .map_err(|e| e.to_string())
    }

    fn to_csv(coshamo: &CoShaMo) -> String {
        let mut csv = Vec::new();
        let tap = coshamo2dctap(coshamo).unwrap();
        tap.write_csv(&mut csv, &TapConfig::default()).unwrap();
        String::from_utf8(csv).unwrap()
    }

    /// The value constraint of a property of a profile with the columns `valueNodeType`,
    /// `valueDataType`, `valueConstraint`, `valueConstraintType` and `valueShape`.
    fn value(cells: &str) -> Result<String, String> {
        let header = "shapeID,propertyID,valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape";
        let coshamo = from_csv(&format!("{header}\nS,p,{cells}\n"))?;
        let (_, shape) = coshamo.shapes().first().unwrap();
        let (_, property) = shape.properties().first().unwrap();
        Ok(property
            .value()
            .to_string()
            .replace("http://example.org/", ":")
            .replace("http://www.w3.org/2001/XMLSchema#", "xsd:"))
    }

    #[test]
    fn value_constraints() {
        for (cells, expected) in [
            (",,,,", "_"),
            ("IRI,,,,", "nodekind(IRI)"),
            ("IRI bnode,,,,", "nodekind(NonLiteral)"),
            ("literal,xsd:string,,,", "xsd:string"),
            (",xsd:string xsd:date,,,", "xsd:string OR xsd:date"),
            ("IRI literal,xsd:string,,,", "xsd:string OR nodekind(IRI)"),
            (",,,,A", "@:A"),
            ("IRI,,,,A ex:B", "nodekind(IRI) AND (@:A OR @:B)"),
            (",,red|ex:blue,,", "[ \"red\" :blue ]"),
            ("IRI,,red|ex:blue,picklist,", "[ :red :blue ]"),
            ("literal,,red|ex:blue,picklist,", "[ \"red\" \"ex:blue\" ]"),
            (",xsd:integer,1|2,,", "[ 1 2 ]"),
            (
                ",,12:30|urn:a|http://a.example/b,,",
                "[ \"12:30\" urn:a http://a.example/b ]",
            ),
            (",,ex:|<http://a.example/>,IRIstem,", "[ :~ ] OR [ http://a.example/~ ]"),
            (",,en|es-MX,languageTag,", "[ @en~ ] OR [ @es-MX~ ]"),
            ("literal,rdf:langString,en,languageTag,", "[ @en~ ]"),
            (",xsd:string,^a,pattern,", "xsd:string AND /^a/"),
            (",,3,minLength,", "MINLENGTH 3"),
            (",xsd:decimal,2.50,maxInclusive,", "xsd:decimal AND MAXINCLUSIVE 2.5"),
        ] {
            assert_eq!(value(cells).as_deref(), Ok(expected), "{cells}");
        }
    }

    #[test]
    fn invalid_statements_are_errors() {
        for (cells, expected) in [
            ("IRI,xsd:string,,,", "valueNodeType is not literal"),
            (",xsd:string,ex:,IRIstem,", "no value"),
            (",rdf:langString,a|b,,", "without their language"),
            (",,other:a,,", "other:a in line 2"),
            (",xsd:string,(,pattern,", "pattern"),
        ] {
            let error = value(cells).unwrap_err();
            assert!(error.contains(expected), "{cells}: {error}");
        }
    }

    #[test]
    fn cardinalities_labels_and_order() {
        let csv = "\
shapeID,shapeLabel,extendsID,propertyID,propertyLabel,mandatory,repeatable,note
Person,A person,Agent,z,Zeta,TRUE,TRUE,The last
,,,a,,FALSE,TRUE,
Agent,,,b,,FALSE,FALSE,
Person,,,c,,TRUE,FALSE,
";
        let expected = "prefixes:
  ex: http://example.org/
  rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns#
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    label: A person
    extends: ex:Agent
    properties:
      ex:z: { card: 1..*, label: Zeta, comment: The last }
      ex:a: { card: 0..* }
      ex:c: {}
  ex:Agent:
    properties:
      ex:b: { card: 0..1 }
";
        let actual = from_csv(csv).unwrap().to_yaml();
        assert_eq!(actual, CoShaMo::from_yaml(expected).unwrap().to_yaml());
    }

    #[test]
    fn repeated_properties_are_additive() {
        let csv = "shapeID,propertyID,valueConstraint\nS,p,a\nS,p,b\n";
        let expected = from_yaml(
            "shapes: { ex:S: { expressions: [ { eachOf: [ { ex:p: { values: ['\"a\"'] } }, { ex:p: { values: ['\"b\"'] } } ] } ] } }",
        );
        let actual = from_csv(csv).unwrap();
        assert_eq!(actual.to_yaml(), expected.to_yaml());
        assert_eq!(to_csv(&actual).lines().count(), 3);
    }

    #[test]
    fn value_constraints_can_be_ignored_and_errors_too() {
        let csv = "shapeID,propertyID,valueNodeType,valueDataType\nS,p,IRI,xsd:string\n";
        let prefixes = from_yaml("shapes: {}").prefixmap().clone();
        for (options, expected) in [
            (ConversionOptions::new().with_ignore_value_constraints(true), "{}"),
            (ConversionOptions::new().with_lossy(true), "{ nodeKind: IRI }"),
        ] {
            let expected = from_yaml(&format!("shapes: {{ ex:S: {{ properties: {{ ex:p: {expected} }} }} }}"));
            assert_eq!(read_csv(csv, options, &prefixes).unwrap().shapes(), expected.shapes());
        }
    }

    #[test]
    fn a_written_profile_keeps_the_model() {
        let coshamo = from_yaml(
            r#"shapes:
  ex:Person:
    label: Person
    extends: [ex:Agent, ex:Thing]
    properties:
      rdf:type: { values: [ex:Human] }
      ex:name: { datatype: xsd:string, label: Name, comment: "First, last" }
      ex:knows: { shape: ex:Person, card: 0..* }
      ex:email: { nodeKind: IRI, card: 1..* }
      ex:state: { values: ['"on"', '"off"'], card: 0..1 }
      ex:rank: { values: [1, 2] }
      ex:age: { datatype: xsd:integer, minInclusive: 18 }
      <http://other.example/p>: { pattern: "^a|b" }
  ex:Agent: {}
  ex:Thing: { properties: { ex:q: {} } }
"#,
        );
        assert_eq!(coshamo.dctap_obstacles(), []);
        let csv = to_csv(&coshamo);
        let actual = read_csv(&csv, ConversionOptions::default(), coshamo.prefixmap()).unwrap();
        assert_eq!(actual.to_yaml(), coshamo.to_yaml(), "{csv}");
    }

    #[test]
    fn all_the_obstacles_are_reported_before_the_conversion() {
        for (shape, reason) in [
            ("{ closed: true }", "CLOSED"),
            ("{ nodeKind: IRI }", "a constraint on the focus node"),
            ("{ properties: { ex:p: { card: 2..3 } } }", "the cardinality 2..3"),
            ("{ properties: { ^ex:p: {} } }", "an inverse path"),
            ("{ properties: { ex:p/ex:q: {} } }", "a property path"),
            (
                "{ properties: { ex:p: { uniqueLang: true } } }",
                "the constraint uniqueLang",
            ),
            ("{ properties: { ex:p: { class: ex:C } } }", "the class"),
            (
                "{ properties: { ex:p: { minLength: 1, maxLength: 2 } } }",
                "several constraints",
            ),
            ("{ properties: { ex:p: { totalDigits: 1 } } }", "TOTALDIGITS"),
            ("{ properties: { ex:p: { pattern: { regex: a, flags: i } } } }", "/a/i"),
            (
                "{ properties: { ex:p: { minInclusive: '\"2020-01-01\"^^xsd:date' } } }",
                "not a number",
            ),
            ("{ properties: { ex:p: { values: [ex:a, 1] } } }", "IRIs and literals"),
            (
                "{ properties: { ex:p: { values: ['\"a\"@en'] } } }",
                "a value with a language",
            ),
            (
                "{ properties: { ex:p: { values: ['\"a|b\"'] } } }",
                "a value that a picklist cannot have",
            ),
            (
                "{ properties: { ex:p: { not: { nodeKind: IRI } } } }",
                "the constraint NOT",
            ),
            (
                "{ properties: { ex:p: { shape: { properties: { ex:q: {} } } } } }",
                "a shape inside another",
            ),
            (
                "{ expressions: [ { oneOf: [ { ex:p: {} }, { ex:q: {} } ] } ] }",
                "alternatives",
            ),
            ("{ closed: nonAsserted }", "CLOSED"),
            ("{ properties: { nonAsserted ex:p: {} } }", "the non-asserted triples"),
            ("{ properties: { ex:p: { reifiers: { nodeKind: IRI } } } }", "reifiers"),
            (
                "{ properties: { ex:p: { tripleTerm: { predicate: ex:q } } } }",
                "the constraint <<(",
            ),
            (
                "{ properties: { ex:p: { direction: rtl } } }",
                "the constraint [ @--rtl ]",
            ),
        ] {
            let coshamo = from_yaml(&format!("shapes: {{ ex:S: {shape}, ex:T: {{ closed: true }} }}"));
            let obstacles = coshamo.dctap_obstacles();
            assert_eq!(obstacles.len(), 2, "{shape}: {obstacles:?}");
            assert!(obstacles[0].reason.contains(reason), "{shape}: {obstacles:?}");
            let error = coshamo2dctap(&coshamo).unwrap_err().to_string();
            assert!(error.contains(reason) && error.contains("DCTAP"), "{error}");
        }
    }
}

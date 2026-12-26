use super::coshamo2uml::CoShaMo2Uml;
use super::{ShEx2UmlConfig, ShEx2UmlError};
use coshamo::{ConversionOptions, ShEx2CoShaMo};
use rudof_viz::{DiagramScope, ImageFormat, VizConfig, VizEngine};
use shex_ast::Schema;
use std::io::Write;
use std::path::Path;

/// Converts ShEx schemas to diagrams through [`CoShaMo`](coshamo::CoShaMo).
pub struct ShEx2Uml {
    converter: CoShaMo2Uml,
}

impl ShEx2Uml {
    pub fn new(config: &ShEx2UmlConfig) -> ShEx2Uml {
        ShEx2Uml {
            converter: CoShaMo2Uml::new(config),
        }
    }

    /// The diagram that [`Self::convert`] builds.
    pub fn diagram(&self) -> &CoShaMo2Uml {
        &self.converter
    }

    /// Same as [`CoShaMo2Uml::as_plantuml`].
    pub fn as_plantuml<W: Write>(
        &self,
        writer: &mut W,
        mode: &DiagramScope,
        viz_config: &VizConfig,
    ) -> Result<(), ShEx2UmlError> {
        self.converter.as_plantuml(writer, mode, viz_config)
    }

    /// Same as [`CoShaMo2Uml::as_image`].
    pub fn as_image<W: Write, P: AsRef<Path>>(
        &self,
        writer: &mut W,
        image_format: ImageFormat,
        mode: &DiagramScope,
        engine: VizEngine,
        viz_config: &VizConfig,
        plantuml_path: P,
    ) -> Result<(), ShEx2UmlError> {
        self.converter
            .as_image(writer, image_format, mode, engine, viz_config, plantuml_path)
    }

    /// Same as [`CoShaMo2Uml::as_html`].
    pub fn as_html<W: Write>(
        &self,
        writer: &mut W,
        mode: &DiagramScope,
        engine: VizEngine,
        viz_config: &VizConfig,
    ) -> Result<(), ShEx2UmlError> {
        self.converter.as_html(writer, mode, engine, viz_config)
    }

    /// It skips what the model does not have, such as semantic actions.
    pub fn convert(&mut self, shex: &Schema) -> Result<(), ShEx2UmlError> {
        let options = ConversionOptions::new().with_outline(true);
        let coshamo = ShEx2CoShaMo::new(options).convert(shex)?;
        self.converter.convert(&coshamo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shex_to_uml::{Name, Uml, UmlCardinality, UmlClass, UmlComponent, UmlEntry, UmlLabel, ValueConstraint};
    use rudof_iri::iri;
    use shex_ast::ShExParser;

    fn converted(shex_str: &str) -> ShEx2Uml {
        let shex = ShExParser::parse(shex_str, None, &iri!("http://example.org/")).unwrap();
        let mut converter = ShEx2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&shex).unwrap();
        converter
    }

    const PERSON_AND_COMPANY: &str = "\
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>

    :Person { :name xsd:string ; :worksFor @:Company * }
    :Company { :name xsd:string }
    :Other { :code xsd:string }";

    fn html_of(converter: &ShEx2Uml, scope: &DiagramScope, engine: VizEngine) -> String {
        let mut out = Vec::new();
        converter
            .as_html(&mut out, scope, engine, &rudof_viz::VizConfig::default())
            .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn as_html_writes_the_schema_as_an_interactive_page() {
        let converter = converted(PERSON_AND_COMPANY);
        for engine in [VizEngine::D3, VizEngine::Cytoscape, VizEngine::JointJs] {
            let html = html_of(&converter, &DiagramScope::all(), engine);
            assert!(html.starts_with("<!DOCTYPE html>"), "{engine}");
            for label in [":Person", ":Company", ":Other", ":worksFor"] {
                assert!(html.contains(&format!("\"{label}\"")), "{engine} misses {label}");
            }
            assert!(html.contains("\"shape\":\"class\""), "{engine}");
        }
    }

    #[test]
    fn as_html_keeps_only_the_neighbours_of_a_shape() {
        let converter = converted(PERSON_AND_COMPANY);
        let html = html_of(&converter, &DiagramScope::neighs(":Company"), VizEngine::D3);
        assert!(html.contains("\":Person\""));
        assert!(html.contains("\":Company\""));
        assert!(!html.contains("\":Other\""));
    }

    #[test]
    fn as_html_reports_an_unknown_shape() {
        let converter = converted(PERSON_AND_COMPANY);
        let mut out = Vec::new();
        let err = converter
            .as_html(
                &mut out,
                &DiagramScope::neighs(":Unknown"),
                VizEngine::D3,
                &rudof_viz::VizConfig::default(),
            )
            .unwrap_err();
        assert!(err.to_string().contains(":Unknown"), "{err}");
    }

    #[test]
    fn a_reference_with_a_node_kind_is_an_arrow() {
        let person = "prefix : <http://example.org/> :Person { :knows @:Person }";
        let with_node_kind = person.replace("@:Person", "NONLITERAL AND @:Person");
        assert_eq!(
            converted(&with_node_kind).converter.uml(),
            converted(person).converter.uml()
        );
    }

    #[test]
    fn test_simple() {
        let shex_str = "\
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>

    :Person {
      :name xsd:string ;
    }";

        let mut expected_uml = Uml::new();

        let mut person = UmlClass::new(Name::new(":Person", Some("http://example.org/Person")));
        person.add_entry(UmlEntry::new(
            Name::new(":name", Some("http://example.org/name")),
            ValueConstraint::datatype(Name::new("xsd:string", Some("http://www.w3.org/2001/XMLSchema#string"))),
            UmlCardinality::OneOne,
        ));
        let (person_node, _found) = expected_uml.get_node_adding_label(&UmlLabel::Class(":Person".to_owned()));
        expected_uml
            .add_component(person_node, UmlComponent::class(person))
            .unwrap();
        let shex = ShExParser::parse(shex_str, None, &iri!("http://example.org/")).unwrap();
        let mut converter = ShEx2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&shex).unwrap();
        let converted_uml = converter.converter.uml();
        assert_eq!(converted_uml, &expected_uml);
    }

    #[test]
    fn test_simple_recursive() {
        let shex_str = "\
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>

    :Person {
      :name xsd:string  ;
      :knows @:Person * ;
    }";

        let mut expected_uml = Uml::new();

        let mut person = UmlClass::new(Name::new(":Person", Some("http://example.org/Person")));
        person.add_entry(UmlEntry::new(
            Name::new(":name", Some("http://example.org/name")),
            ValueConstraint::datatype(Name::new("xsd:string", Some("http://www.w3.org/2001/XMLSchema#string"))),
            UmlCardinality::OneOne,
        ));
        let (person_node, _found) = expected_uml.get_node_adding_label(&UmlLabel::Class(":Person".to_owned()));
        expected_uml
            .add_component(person_node, UmlComponent::class(person))
            .unwrap();
        expected_uml.make_link(
            person_node,
            person_node,
            Name::new(":knows", Some("http://example.org/knows")),
            UmlCardinality::Star,
        );
        let shex = ShExParser::parse(shex_str, None, &iri!("http://example.org/")).unwrap();
        let mut converter = ShEx2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&shex).unwrap();
        let converted_uml = converter.converter.uml();
        assert_eq!(converted_uml, &expected_uml);
    }

    #[test]
    fn test_two_shapes() {
        let shex_str = "\
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>

    :Person {
      :name xsd:string  ;
      :worksFor @:Company * ;
    }
    
    :Company {
      :name xsd:string ;
    }";

        let mut expected_uml = Uml::new();

        let mut person = UmlClass::new(Name::new(":Person", Some("http://example.org/Person")));
        person.add_entry(UmlEntry::new(
            Name::new(":name", Some("http://example.org/name")),
            ValueConstraint::datatype(Name::new("xsd:string", Some("http://www.w3.org/2001/XMLSchema#string"))),
            UmlCardinality::OneOne,
        ));
        let mut company = UmlClass::new(Name::new(":Company", Some("http://example.org/Company")));
        company.add_entry(UmlEntry::new(
            Name::new(":name", Some("http://example.org/name")),
            ValueConstraint::datatype(Name::new("xsd:string", Some("http://www.w3.org/2001/XMLSchema#string"))),
            UmlCardinality::OneOne,
        ));
        let (person_node, _found) = expected_uml.get_node_adding_label(&UmlLabel::Class(":Person".to_owned()));
        let (company_node, _found) = expected_uml.get_node_adding_label(&UmlLabel::Class(":Company".to_owned()));

        expected_uml
            .add_component(person_node, UmlComponent::class(person))
            .unwrap();
        expected_uml
            .add_component(company_node, UmlComponent::class(company))
            .unwrap();

        expected_uml.make_link(
            person_node,
            company_node,
            Name::new(":worksFor", Some("http://example.org/worksFor")),
            UmlCardinality::Star,
        );
        let shex = ShExParser::parse(shex_str, None, &iri!("http://example.org/")).unwrap();
        let mut converter = ShEx2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&shex).unwrap();
        let converted_uml = converter.converter.uml();
        assert_eq!(converted_uml, &expected_uml);
    }

    #[test]
    fn test_disjunction_datatypes() {
        let shex_str = "\
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>

    :A {
      :code xsd:string OR xsd:integer ;
    }";

        let mut expected_uml = Uml::new();

        let mut a = UmlClass::new(Name::new(":A", Some("http://example.org/A")));
        a.add_entry(UmlEntry::new(
            Name::new(":code", Some("http://example.org/code")),
            ValueConstraint::Or {
                values: vec![
                    ValueConstraint::datatype(Name::new(
                        "xsd:integer",
                        Some("http://www.w3.org/2001/XMLSchema#integer"),
                    )),
                    ValueConstraint::datatype(Name::new("xsd:string", Some("http://www.w3.org/2001/XMLSchema#string"))),
                ],
            },
            UmlCardinality::OneOne,
        ));
        let (a_node, _found) = expected_uml.get_node_adding_label(&UmlLabel::Class(":A".to_owned()));

        expected_uml.add_component(a_node, UmlComponent::class(a)).unwrap();

        let shex = ShExParser::parse(shex_str, None, &iri!("http://example.org/")).unwrap();
        let mut converter = ShEx2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&shex).unwrap();
        let converted_uml = converter.converter.uml();
        assert_eq!(converted_uml, &expected_uml);
    }

    /// The lines of a diagram, without the links.
    fn lines(shex_str: &str) -> Vec<String> {
        let mut out = Vec::new();
        let prefixes = "prefix : <http://example.org/>\nprefix xsd: <http://www.w3.org/2001/XMLSchema#>\n";
        converted(&format!("{prefixes}{shex_str}"))
            .as_plantuml(&mut out, &DiagramScope::all(), &rudof_viz::VizConfig::default())
            .unwrap();
        let text = String::from_utf8(out).unwrap();
        // [[http://example.org/p :p]]
        let mut parts = text.split("[[");
        let mut text = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let (link, rest) = part.split_once("]]").unwrap();
            text.push_str(link.split_once(' ').map_or(link, |(_, name)| name));
            text.push_str(rest);
        }
        text.lines().map(|line| line.trim().to_owned()).collect()
    }

    fn assert_line(shex_str: &str, expected: &str) {
        let lines = lines(shex_str);
        assert!(
            lines.iter().any(|line| line.contains(expected)),
            "{shex_str}: no '{expected}' in\n{}",
            lines.join("\n")
        );
    }

    #[test]
    fn the_constraints_of_a_property_are_text() {
        for (constraint, expected) in [
            ("xsd:string MINLENGTH 1 MAXLENGTH 5 /a/", ":p : xsd:string AND "),
            ("LENGTH 5", ":p : length=5"),
            ("[ :a \"x\" @en~ 5 ]", ":p : "),
            ("[ :a~ ]", ":p : [ :a~ ]"),
            ("NOT [ :a ]", ":p : NOT [ :a ]"),
            ("IRI {2,3}", ":p : iri 2-3"),
            ("IRI {2}", ":p : iri {2}"),
            ("IRI {2,}", ":p : iri 2-*"),
            ("xsd:string OR @:T", " OR "),
            ("@:T AND /a/", ":p : pattern=a"),
        ] {
            assert_line(&format!(":S {{ :p {constraint} }} :T {{ }}"), expected);
        }
    }

    #[test]
    fn every_triple_expression_is_in_the_class() {
        let shape = ":S { ^:a . ; ( :b . | :c . + ) ; ( :d . {2} ; :e . ) {3} }";
        for expected in ["^:a : .", ":b : . ?", ":c : . *", ":d : . {6}", ":e : . {3}"] {
            assert_line(shape, expected);
        }
        // The values that EXTRA accepts are not another property
        let lines = lines(":S EXTRA :p { :p [ :a ] }");
        assert_eq!(lines.iter().filter(|line| line.starts_with(":p")).count(), 1);
    }

    #[test]
    fn the_constraints_of_a_shape_are_in_the_class() {
        assert_line(":S IRI AND { :p . }", "iri");
        assert_line(":S @:A OR @:B  :A { } :B { }", "@:A OR @:B");
        // As with EXTENDS
        let triangles = |shape: &str| lines(shape).iter().filter(|line| line.contains("|>")).count();
        assert_eq!(triangles(":S @:T AND { :p . } :T { :q . }"), 1);
        assert_eq!(triangles(":S EXTENDS @:T { :p . } :T { :q . }"), 1);
    }

    #[test]
    fn a_shape_without_a_label_has_a_class() {
        let shape = ":S { :address { :street xsd:string } }";
        assert_line(shape, "\":S/:address\"");
        assert_line(shape, ":street : xsd:string");
    }

    #[test]
    fn logical_operators_of_shapes_have_a_class() {
        for (operator, class) in [
            ("@:A OR @:B", "\"OR\""),
            ("@:A AND @:B", "\"AND\""),
            ("NOT @:A", "\"NOT\""),
        ] {
            assert_line(&format!(":S {{ :p {operator} }} :A {{ :q . }} :B {{ :r . }}"), class);
        }
    }

    #[test]
    fn a_reference_to_a_triple_expression_shows_its_properties() {
        assert_line(":S { :q . ; &:e } :T { $:e :p IRI }", ":p : iri");
    }
}

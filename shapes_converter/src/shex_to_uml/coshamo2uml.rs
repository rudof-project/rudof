use super::{
    Name, NodeId, ShEx2UmlConfig, ShEx2UmlError, Uml, UmlCardinality, UmlClass, UmlComponent, UmlEntry, UmlLabel,
    UmlLabelType, ValueConstraint,
};
use coshamo::{Annotations, CoShaMo, Facet, NodeKind, Path, Property, Shape, ShapeLabel, Stem, Value};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_viz::{BoxId, DiagramScope, RenderError, VizEngine};
use std::collections::BTreeSet;
use std::io::Write;

/// Converts CoShaMo models to diagrams similar to UML class diagrams.
///
/// A shape is a class. A property is an attribute, or an arrow if its values have another shape.
pub struct CoShaMo2Uml {
    config: ShEx2UmlConfig,
    uml: Uml,
    prefixmap: PrefixMap,
}

impl CoShaMo2Uml {
    pub fn new(config: &ShEx2UmlConfig) -> Self {
        CoShaMo2Uml {
            config: config.clone(),
            uml: Uml::new(),
            prefixmap: PrefixMap::new(),
        }
    }

    pub fn uml(&self) -> &Uml {
        &self.uml
    }

    /// Renders this UML diagram as PlantUML text, with the settings of `viz_config`.
    pub fn as_plantuml<W: Write>(
        &self,
        writer: &mut W,
        mode: &DiagramScope,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), ShEx2UmlError> {
        let diagram = self.scoped_diagram(mode)?;
        rudof_viz::render_with_config(&diagram, VizEngine::PlantUml, viz_config, writer)?;
        Ok(())
    }

    /// Renders this UML diagram to an image using the given [`VizEngine`], with the settings of
    /// `viz_config`.
    ///
    /// `plantuml_path` is only consulted when `engine` is `VizEngine::PlantUml`.
    /// Always fails on `wasm`, where the external renderers can't be run.
    pub fn as_image<W: Write, P: AsRef<std::path::Path>>(
        &self,
        writer: &mut W,
        image_format: rudof_viz::ImageFormat,
        mode: &DiagramScope,
        engine: VizEngine,
        viz_config: &rudof_viz::VizConfig,
        plantuml_path: P,
    ) -> Result<(), ShEx2UmlError> {
        let diagram = self.scoped_diagram(mode)?;
        rudof_viz::render_image_with_config(
            &diagram,
            image_format,
            engine,
            viz_config,
            plantuml_path.as_ref(),
            writer,
        )?;
        Ok(())
    }

    /// Renders this UML diagram as a standalone, interactive HTML page using `engine`, which
    /// must be an interactive engine (see [`VizEngine::is_interactive`]), with the settings of
    /// `viz_config`. Works on `wasm` too.
    pub fn as_html<W: Write>(
        &self,
        writer: &mut W,
        mode: &DiagramScope,
        engine: VizEngine,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), ShEx2UmlError> {
        let diagram = self.scoped_diagram(mode)?;
        rudof_viz::render_html_with_config(&diagram, engine, viz_config, writer)?;
        Ok(())
    }

    fn scoped_diagram(&self, mode: &DiagramScope) -> Result<rudof_viz::Diagram, ShEx2UmlError> {
        let diagram = self.uml.to_diagram(&self.config);
        match mode {
            DiagramScope::All => Ok(diagram),
            DiagramScope::Neighs(str) => {
                let label = UmlLabel::Class(str.clone());
                match self.uml.get_node(&label) {
                    Some(node_id) => Ok(diagram.scoped_by_id(BoxId::new(node_id.as_usize()))),
                    None => Err(RenderError::BoxNotFound { title: str.clone() }.into()),
                }
            },
        }
    }
    /// Adds the shapes of a model to the diagram.
    pub fn convert(&mut self, coshamo: &CoShaMo) -> Result<(), ShEx2UmlError> {
        self.prefixmap = coshamo.prefixmap().clone();
        for (label, shape) in coshamo.shapes() {
            let name = label2name(label, &self.prefixmap);
            let (node, _) = self.uml.get_node_adding_label(&UmlLabel::Class(name.name()));
            self.convert_shape(name, shape, node)?;
        }
        Ok(())
    }

    fn convert_shape(&mut self, mut name: Name, shape: &Shape, node: NodeId) -> Result<(), ShEx2UmlError> {
        self.add_label(&mut name, shape.annotations());
        let mut class = UmlClass::new(name.clone());

        // `:Employee @:Person AND { ... }` is also a generalization
        let (parents, constraints): (Vec<_>, Vec<_>) = shape
            .constraint()
            .conjuncts()
            .into_iter()
            .partition(|c| matches!(c, coshamo::ValueConstraint::Ref(_)));
        let parents = parents.into_iter().filter_map(|c| match c {
            coshamo::ValueConstraint::Ref(label) => Some(label),
            _ => None,
        });
        for parent in shape.extends().iter().chain(parents) {
            let parent = self.referenced_class(parent)?;
            self.uml.add_extends(&node, &parent);
            class.add_extends(&parent);
        }
        if !constraints.is_empty() {
            class.set_constraint(conjunction(&constraints, &self.prefixmap));
        }
        for (path, property) in shape.property_ranges() {
            self.convert_property(&mut class, node, &path, &property)?;
        }
        Ok(self.uml.update_component(node, UmlComponent::class(class))?)
    }

    fn convert_property(
        &mut self,
        class: &mut UmlClass,
        node: NodeId,
        path: &Path,
        property: &Property,
    ) -> Result<(), ShEx2UmlError> {
        let mut name = path2name(path, &self.prefixmap);
        self.add_label(&mut name, property.annotations());
        let cardinality = UmlCardinality::from(property.cardinality());

        let conjuncts = property.value().conjuncts();
        let (mut targets, mut others): (Vec<_>, Vec<_>) = conjuncts.into_iter().partition(|c| is_shape(c));
        let mut operator = UmlLabelType::And;
        if let ([], [coshamo::ValueConstraint::Or(alternatives)]) = (targets.as_slice(), others.as_slice())
            && alternatives.iter().all(is_shape)
        {
            operator = UmlLabelType::Or;
            targets = alternatives.iter().collect();
            others.clear();
        } else if let ([], [coshamo::ValueConstraint::Not(negated)]) = (targets.as_slice(), others.as_slice())
            && is_shape(negated)
        {
            operator = UmlLabelType::Not;
            targets = vec![negated];
            others.clear();
        }

        if !targets.is_empty() {
            // The arrow does not show that the values are nodes
            others.retain(|c| !matches!(c, coshamo::ValueConstraint::NodeKind(_)));
            let mut nodes = BTreeSet::new();
            for target in &targets {
                nodes.insert(self.target_node(target, class, &name)?);
            }
            let target = match nodes.first() {
                Some(target) if nodes.len() == 1 && operator != UmlLabelType::Not => *target,
                _ => self.logical_node(nodes, &operator)?,
            };
            self.uml.make_link(node, target, name.clone(), cardinality.clone());
        }
        if targets.is_empty() || !others.is_empty() || !property.set_constraints().is_empty() {
            let value = with_set_constraints(conjunction(&others, &self.prefixmap), property, &self.prefixmap);
            class.add_entry(UmlEntry::new(name, value, cardinality));
        }
        Ok(())
    }

    /// The class of a shape that other shapes use.
    fn referenced_class(&mut self, label: &ShapeLabel) -> Result<NodeId, ShEx2UmlError> {
        let name = label2name(label, &self.prefixmap);
        let (node, found) = self.uml.get_node_adding_label(&UmlLabel::Class(name.name()));
        if !found {
            let class = UmlComponent::class(UmlClass::new(name));
            self.uml.add_component(node, class)?;
        }
        Ok(node)
    }

    fn target_node(
        &mut self,
        target: &coshamo::ValueConstraint,
        class: &UmlClass,
        property: &Name,
    ) -> Result<NodeId, ShEx2UmlError> {
        match target {
            coshamo::ValueConstraint::Shape(shape) => {
                // A shape without a label
                let name = format!("{}/{}", class.name(), property.name());
                let names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}/{n}")));
                let mut names = names.filter(|name| self.uml.get_node(&UmlLabel::Class(name.clone())).is_none());
                let name = names.next().unwrap_or(name);
                let (node, _) = self.uml.get_node_adding_label(&UmlLabel::Class(name.clone()));
                self.convert_shape(Name::new(&name, None), shape, node)?;
                Ok(node)
            },
            coshamo::ValueConstraint::Ref(label) => self.referenced_class(label),
            other => Err(ShEx2UmlError::not_implemented(&format!("{other} as a class"))),
        }
    }

    /// The box `AND`, `OR` or `NOT` with arrows to some classes.
    fn logical_node(&mut self, members: BTreeSet<NodeId>, operator: &UmlLabelType) -> Result<NodeId, ShEx2UmlError> {
        let index = self.uml.get_logical_component_idx(&members, operator);
        let label = UmlLabel::mk_logical_label(operator, index);
        let (node, found) = self.uml.get_node_adding_label(&label);
        if !found {
            let component = match (operator, members.first()) {
                (UmlLabelType::Not, Some(member)) => UmlComponent::not(*member),
                (UmlLabelType::Or, _) => UmlComponent::or(members.clone()),
                _ => UmlComponent::and(members.clone()),
            };
            self.uml.add_component(node, component)?;
            for member in members {
                self.uml
                    .make_link(node, member, Name::new("member", None), UmlCardinality::OneOne);
            }
        }
        Ok(node)
    }

    fn add_label(&self, name: &mut Name, annotations: &Annotations) {
        let mut labels = self.config.annotation_label().into_iter();
        if let Some(label) = labels.find_map(|predicate| annotations.text(predicate)) {
            name.add_label(label);
        }
    }
}

fn is_shape(constraint: &coshamo::ValueConstraint) -> bool {
    matches!(
        constraint,
        coshamo::ValueConstraint::Ref(_) | coshamo::ValueConstraint::Shape(_)
    )
}

fn iri2name(iri: &IriS, prefixmap: &PrefixMap) -> Name {
    Name::new(&prefixmap.qualify(iri), Some(iri.as_str()))
}

fn label2name(label: &ShapeLabel, prefixmap: &PrefixMap) -> Name {
    match label {
        ShapeLabel::Iri(iri) => iri2name(iri, prefixmap),
        ShapeLabel::BNode(_) => Name::new(&label.to_string(), None),
    }
}

fn path2name(path: &Path, prefixmap: &PrefixMap) -> Name {
    let text = path.to_sparql(&|iri| prefixmap.qualify(iri));
    Name::new(&text, path.predicate().map(IriS::as_str))
}

/// The text of a constraint in a class: `NodeKind`, `Datatype`, facets and values, in this order.
fn conjunction(constraints: &[&coshamo::ValueConstraint], prefixmap: &PrefixMap) -> ValueConstraint {
    use coshamo::ValueConstraint as C;
    let facets = constraints.iter().filter_map(|c| match c {
        C::Facet(facet) => Some(facet),
        _ => None,
    });
    let facets = facets2names(&facets.collect::<Vec<_>>());
    let others = constraints.iter().filter(|c| !matches!(c, C::Facet(_)));
    let (types, others): (Vec<_>, Vec<_>) =
        others.partition(|c| matches!(c, C::Datatype(_) | C::NodeKind(_) | C::Class(_)));
    let convert = |c: &&C| constraint2uml(c, prefixmap);
    let mut values: Vec<_> = types.into_iter().map(convert).collect();
    if !facets.is_empty() {
        values.push(ValueConstraint::Facet(facets));
    }
    values.extend(others.into_iter().map(convert));
    match values.len() {
        0 => ValueConstraint::Any,
        1 => values.remove(0),
        _ => ValueConstraint::and(values),
    }
}

/// The text of all the constraints of a property, without arrows.
pub(crate) fn property2uml(property: &Property, prefixmap: &PrefixMap) -> ValueConstraint {
    let value = conjunction(&property.value().conjuncts(), prefixmap);
    with_set_constraints(value, property, prefixmap)
}

/// Adds `uniqueLang` and `lessThan=ex:end`, similar to the facets.
fn with_set_constraints(value: ValueConstraint, property: &Property, prefixmap: &PrefixMap) -> ValueConstraint {
    let texts = property.set_constraints().iter().map(|constraint| {
        let path = constraint.path();
        let path = path.map(|path| format!("={}", path.to_sparql(&|iri| prefixmap.qualify(iri))));
        let text = format!("{}{}", constraint.name(), path.unwrap_or_default());
        ValueConstraint::Facet(vec![Name::new(&text, None)])
    });
    let mut values: Vec<_> = texts.collect();
    if values.is_empty() {
        return value;
    }
    match value {
        ValueConstraint::Any => {},
        ValueConstraint::And { values: others } => values.splice(..0, others).for_each(drop),
        other => values.insert(0, other),
    }
    match values.len() {
        1 => values.remove(0),
        _ => ValueConstraint::and(values),
    }
}

/// The text of a constraint, without arrows.
pub(crate) fn constraint2uml(constraint: &coshamo::ValueConstraint, prefixmap: &PrefixMap) -> ValueConstraint {
    use coshamo::ValueConstraint as C;
    match constraint {
        C::Any => ValueConstraint::Any,
        C::Datatype(iri) => ValueConstraint::datatype(iri2name(iri, prefixmap)),
        C::NodeKind(kind) => ValueConstraint::Kind(Name::new(kind2str(*kind), None)),
        C::Class(iri) => ValueConstraint::Class(iri2name(iri, prefixmap)),
        C::Ref(label) => ValueConstraint::Ref(label2name(label, prefixmap)),
        C::Values(values) => ValueConstraint::ValueSet(values.iter().map(|v| value2name(v, prefixmap)).collect()),
        C::Stem(stem) => {
            let stem = match stem {
                Stem::Iri(iri) => prefixmap.qualify(iri),
                Stem::Literal(text) => coshamo::Literal::string(text).to_string(),
                Stem::Language(lang) => format!("@{lang}"),
            };
            ValueConstraint::ValueSet(vec![Name::new(&format!("{stem}~"), None)])
        },
        C::Language(lang) => ValueConstraint::ValueSet(vec![Name::new(&format!("@{lang}"), None)]),
        C::Facet(_) | C::And(_) => conjunction(&constraint.conjuncts(), prefixmap),
        C::Or(alternatives) => ValueConstraint::or(alternatives.iter().map(|c| constraint2uml(c, prefixmap)).collect()),
        C::Not(negated) => ValueConstraint::not_value(constraint2uml(negated, prefixmap)),
        C::Shape(shape) => {
            let entries = shape.property_ranges().into_iter().map(|(path, property)| {
                let value = property2uml(&property, prefixmap);
                UmlEntry::new(path2name(&path, prefixmap), value, property.cardinality().into())
            });
            ValueConstraint::Shape(entries.collect())
        },
    }
}

fn kind2str(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Iri => "iri",
        NodeKind::BNode => "bnode",
        NodeKind::Literal => "literal",
        NodeKind::NonLiteral => "nonliteral",
        NodeKind::BNodeOrLiteral => "(bnode OR literal)",
        NodeKind::IriOrLiteral => "(iri OR literal)",
    }
}

fn value2name(value: &Value, prefixmap: &PrefixMap) -> Name {
    match value {
        Value::Iri(iri) => iri2name(iri, prefixmap),
        Value::Literal(literal) => Name::new(&literal.to_turtle(|iri| prefixmap.qualify(iri)), None),
    }
}

fn facets2names(facets: &[&Facet]) -> Vec<Name> {
    let length = facets.iter().find_map(|facet| match facet {
        Facet::MinLength(n) if facets.contains(&&Facet::MaxLength(*n)) => Some(*n),
        _ => None,
    });
    let others = facets
        .iter()
        .filter(|f| length.is_none() || !matches!(f, Facet::MinLength(_) | Facet::MaxLength(_)));
    let names = others.map(|facet| match facet {
        Facet::MinLength(n) => format!("minLength={n}"),
        Facet::MaxLength(n) => format!("maxLength={n}"),
        Facet::Pattern(pattern) => match pattern.flags() {
            Some(flags) => format!("pattern={} (flags={flags})", pattern.regex()),
            None => format!("pattern={}", pattern.regex()),
        },
        Facet::MinInclusive(n) => format!("minInclusive={}", n.literal().lexical_form()),
        Facet::MinExclusive(n) => format!("minExclusive={}", n.literal().lexical_form()),
        Facet::MaxInclusive(n) => format!("maxInclusive={}", n.literal().lexical_form()),
        Facet::MaxExclusive(n) => format!("maxExclusive={}", n.literal().lexical_form()),
        Facet::TotalDigits(n) => format!("totalDigits={n}"),
        Facet::FractionDigits(n) => format!("fractionDigits={n}"),
    });
    let length = length.map(|n| format!("length={n}"));
    length
        .into_iter()
        .chain(names)
        .map(|name| Name::new(&name, None))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::outline;

    fn converted(shex_str: &str) -> CoShaMo2Uml {
        let mut converter = CoShaMo2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&outline(shex_str)).unwrap();
        converter
    }

    const PERSON_AND_COMPANY: &str = "\
    prefix : <http://example.org/>
    prefix xsd: <http://www.w3.org/2001/XMLSchema#>

    :Person { :name xsd:string ; :worksFor @:Company * }
    :Company { :name xsd:string }
    :Other { :code xsd:string }";

    fn html_of(converter: &CoShaMo2Uml, scope: &DiagramScope, engine: VizEngine) -> String {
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
        assert_eq!(converted(&with_node_kind).uml(), converted(person).uml());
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
        let converter = converted(shex_str);
        let converted_uml = converter.uml();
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
        let converter = converted(shex_str);
        let converted_uml = converter.uml();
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
        let converter = converted(shex_str);
        let converted_uml = converter.uml();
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

        let converter = converted(shex_str);
        let converted_uml = converter.uml();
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

    #[test]
    fn property_paths_and_set_constraints_are_in_the_diagram() {
        let source = "
prefixes: { ex: http://example.org/, xsd: http://www.w3.org/2001/XMLSchema# }
shapes:
  ex:Event:
    properties:
      ex:start: { datatype: xsd:date, lessThan: ex:end }
      ex:title: { uniqueLang: true, card: 0..* }
      ex:venue/ex:country: { nodeKind: IRI }
      ex:partOf*: { shape: ex:Event, disjoint: ex:cancels, card: 0..* }
";
        let mut converter = CoShaMo2Uml::new(&ShEx2UmlConfig::default());
        converter.convert(&CoShaMo::from_yaml(source).unwrap()).unwrap();
        let mut plantuml = Vec::new();
        converter
            .as_plantuml(&mut plantuml, &DiagramScope::all(), &rudof_viz::VizConfig::default())
            .unwrap();
        let plantuml = String::from_utf8(plantuml).unwrap();
        for expected in [
            "xsd:date]] AND lessThan=ex:end",
            " : uniqueLang *",
            "ex:venue/ex:country : iri",
            "ex:partOf* : disjoint=ex:cancels *",
            "1 --> \"*\" 1 : ex:partOf*",
        ] {
            assert!(plantuml.contains(expected), "{expected}: {plantuml}");
        }
    }
}

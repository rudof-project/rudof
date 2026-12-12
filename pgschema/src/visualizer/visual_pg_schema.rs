use crate::boolean_expr::BooleanExpr;
use crate::card::{Card, Max};
use crate::label_property_spec::LabelPropertySpec;
use crate::pgs::PropertyGraphSchema;
use crate::property_value_spec::{PropertyValue, PropertyValueSpec, Type, TypeSpec};
use crate::value::Value;
use crate::value_type::ValueType;
use crate::visualizer::errors::PgVisualizerError;
use crate::visualizer::pg_visualizer_config::{EDGE_STEREOTYPE, NODE_STEREOTYPE, PgVisualizationConfig};
use rudof_viz::{
    BoxId, Connector, ConnectorKind, Diagram, DiagramBox, DiagramRenderer, DiagramScope, Shape,
    backends::plantuml::PlantUmlBackend,
};
use std::collections::HashMap;
use std::io::Write;

/// A PG-Schema prepared for drawing, in the same way as a ShEx schema.
///
/// Each node type is a class box. The title has the type name and the labels, and the only
/// compartment has one line per property, in PG-Schema syntax. A reference `@T` in the labels
/// is a generalization arrow to the box of `T`. Each edge type is a box between the boxes of its
/// endpoints, as in [`crate::visualizer::VisualPGGraph`].
pub struct VisualPGSchema<'a> {
    schema: &'a PropertyGraphSchema,
    config: PgVisualizationConfig,
}

/// The boxes of the diagram, by the text that identifies them.
struct Boxes {
    diagram: Diagram,
    types: HashMap<String, BoxId>,
    endpoints: HashMap<String, BoxId>,
    next_id: usize,
}

impl Boxes {
    fn add(&mut self, b: impl FnOnce(BoxId) -> DiagramBox) -> BoxId {
        let id = BoxId::new(self.next_id);
        self.next_id += 1;
        self.diagram.add_box(b(id));
        id
    }
}

impl<'a> VisualPGSchema<'a> {
    pub fn from_schema(schema: &'a PropertyGraphSchema, config: PgVisualizationConfig) -> Self {
        VisualPGSchema { schema, config }
    }

    /// Builds the [`Diagram`] of the schema. Node type boxes come first, sorted by name, then
    /// edge type boxes, sorted by name, with the boxes of their endpoints.
    pub fn to_diagram(&self) -> Diagram {
        let diagram = Diagram::new()
            .with_style_sheet(self.config.style_sheet())
            .with_hide_circles(true)
            .with_hide_empty_members(true);
        let mut boxes = Boxes {
            diagram,
            types: HashMap::new(),
            endpoints: HashMap::new(),
            next_id: 0,
        };
        let node_types = self.schema.node_types();
        for (name, spec) in &node_types {
            let (labels, _) = split_references(spec);
            let title = self.title(type_name(name), &labels);
            let id = boxes.add(|id| self.class_box(id, NODE_STEREOTYPE, title, spec));
            boxes.types.insert((*name).to_owned(), id);
        }
        for (name, spec) in &node_types {
            let (_, references) = split_references(spec);
            for reference in references {
                let parent = self.type_box(&mut boxes, &reference);
                boxes.diagram.add_connector(Connector::new(
                    boxes.types[*name],
                    parent,
                    ConnectorKind::Generalization,
                ));
            }
        }
        for (name, edge_type) in self.schema.edge_types() {
            let source = self.endpoint_box(&mut boxes, &edge_type.source);
            let target = self.endpoint_box(&mut boxes, &edge_type.target);
            let spec = edge_type.edge.label_property_spec();
            let title = self.title(type_name(name), &label_text(spec));
            let id = boxes.add(|id| self.class_box(id, EDGE_STEREOTYPE, title, spec));
            boxes
                .diagram
                .add_connector(Connector::new(source, id, ConnectorKind::Association));
            boxes
                .diagram
                .add_connector(Connector::new(id, target, ConnectorKind::Association));
        }
        boxes.diagram
    }

    fn class_box(&self, id: BoxId, stereotype: &str, title: String, spec: &LabelPropertySpec) -> DiagramBox {
        DiagramBox::new(id, Shape::Class, title)
            .with_stereotype(stereotype)
            .with_compartments(property_compartments(spec))
    }

    /// The box of the node type `name`, or a box `@name` if the schema has no such type.
    fn type_box(&self, boxes: &mut Boxes, name: &str) -> BoxId {
        if let Some(id) = boxes.types.get(name) {
            return *id;
        }
        let id = boxes.add(|id| DiagramBox::new(id, Shape::Class, format!("@{name}")).with_stereotype(NODE_STEREOTYPE));
        boxes.types.insert(name.to_owned(), id);
        id
    }

    /// An endpoint `@T` is the box of `T`. Other endpoints have their own box, shared by the
    /// endpoints with the same labels and properties.
    fn endpoint_box(&self, boxes: &mut Boxes, spec: &LabelPropertySpec) -> BoxId {
        if let LabelPropertySpec::Ref(name) = spec {
            return self.type_box(boxes, name);
        }
        let labels = label_text(spec);
        let key = format!("{labels}\n{}", property_compartments(spec).join("\n"));
        if let Some(id) = boxes.endpoints.get(&key) {
            return *id;
        }
        let title = self.title(None, &labels);
        let id = boxes.add(|id| self.class_box(id, NODE_STEREOTYPE, title, spec));
        boxes.endpoints.insert(key, id);
        id
    }

    /// `name : labels`, as in the PG-Schema syntax, without the name if it is hidden or missing.
    fn title(&self, name: Option<&str>, labels: &str) -> String {
        match name.filter(|_| self.config.show_ids()) {
            Some(name) if labels.is_empty() => name.to_owned(),
            Some(name) => format!("{name} : {labels}"),
            None if labels.is_empty() => " ".to_owned(),
            None => labels.to_owned(),
        }
    }

    /// Renders the schema as PlantUML text, with the settings of `viz_config`.
    ///
    /// `mode` is ignored: schemas are always drawn in full.
    pub fn as_plantuml<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), PgVisualizerError> {
        PlantUmlBackend::default()
            .with_config(viz_config.clone())
            .render(&self.to_diagram(), writer)?;
        Ok(())
    }

    /// Renders the schema to an image with `engine`, with the settings of `viz_config`.
    ///
    /// `mode` is ignored. `plantuml_path` is only used when `engine` is PlantUML. Always fails
    /// on `wasm`, where the external renderers cannot run.
    pub fn as_image<W: Write, P: AsRef<std::path::Path>>(
        &self,
        writer: &mut W,
        image_format: rudof_viz::ImageFormat,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
        plantuml_path: P,
    ) -> Result<(), PgVisualizerError> {
        rudof_viz::render_image_with_config(
            &self.to_diagram(),
            image_format,
            engine,
            viz_config,
            plantuml_path.as_ref(),
            writer,
        )?;
        Ok(())
    }

    /// Renders the schema as a standalone, interactive HTML page with `engine`, which must be
    /// interactive. Works on `wasm` too.
    pub fn as_html<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), PgVisualizerError> {
        rudof_viz::render_html_with_config(&self.to_diagram(), engine, viz_config, writer)?;
        Ok(())
    }
}

/// The parser gives the types without a name a number as their name.
fn type_name(name: &str) -> Option<&str> {
    if name.parse::<usize>().is_ok() {
        None
    } else {
        Some(name)
    }
}

/// The labels of a node type without the references in its top-level conjunction, and those
/// references, which are drawn as generalizations.
fn split_references(spec: &LabelPropertySpec) -> (String, Vec<String>) {
    let mut conjuncts = Vec::new();
    collect_conjuncts(labels_of(spec), &mut conjuncts);
    let mut labels = Vec::new();
    let mut references = Vec::new();
    for conjunct in conjuncts {
        match conjunct {
            LabelPropertySpec::Ref(name) => references.push(name.clone()),
            LabelPropertySpec::Empty => {},
            other => labels.push(label_expr(other, true)),
        }
    }
    (labels.join(" & "), references)
}

fn collect_conjuncts<'s>(spec: &'s LabelPropertySpec, conjuncts: &mut Vec<&'s LabelPropertySpec>) {
    match spec {
        LabelPropertySpec::And(left, right) => {
            collect_conjuncts(left, conjuncts);
            collect_conjuncts(right, conjuncts);
        },
        other => conjuncts.push(other),
    }
}

/// The label part of a specification, without its properties.
fn labels_of(spec: &LabelPropertySpec) -> &LabelPropertySpec {
    match spec {
        LabelPropertySpec::Content(labels, _) => labels,
        other => other,
    }
}

fn label_text(spec: &LabelPropertySpec) -> String {
    label_expr(labels_of(spec), false)
}

/// A label expression in PG-Schema syntax. `in_and` puts a disjunction in parentheses.
fn label_expr(spec: &LabelPropertySpec, in_and: bool) -> String {
    match spec {
        LabelPropertySpec::Empty => String::new(),
        LabelPropertySpec::Label(label) => label.clone(),
        LabelPropertySpec::Ref(name) => format!("@{name}"),
        LabelPropertySpec::Optional(spec) => format!("[{}]", label_expr(spec, false)),
        LabelPropertySpec::And(left, right) => {
            format!("{} & {}", label_expr(left, true), label_expr(right, true))
        },
        LabelPropertySpec::Or(left, right) => {
            let text = format!("{} | {}", label_expr(left, false), label_expr(right, false));
            if in_and { format!("({text})") } else { text }
        },
        LabelPropertySpec::Open(spec) => format!("{} OPEN", label_expr(spec, in_and)),
        LabelPropertySpec::Content(labels, _) => label_expr(labels, in_and),
    }
}

/// One compartment with a line per property, or no compartment if there are no properties.
fn property_compartments(spec: &LabelPropertySpec) -> Vec<String> {
    let LabelPropertySpec::Content(_, value_spec) = spec else {
        return Vec::new();
    };
    let (value, open) = match value_spec {
        PropertyValueSpec::Closed(value) => (value, false),
        PropertyValueSpec::Open(value) => (value, true),
    };
    let mut lines = Vec::new();
    collect_properties(value, &mut lines);
    if open {
        lines.push("OPEN".to_owned());
    }
    if lines.is_empty() {
        Vec::new()
    } else {
        vec![lines.join("\n")]
    }
}

fn collect_properties(value: &PropertyValue, lines: &mut Vec<String>) {
    match value {
        PropertyValue::EachOf(left, right) => {
            collect_properties(left, lines);
            collect_properties(right, lines);
        },
        PropertyValue::Empty => {},
        other => lines.push(property_expr(other)),
    }
}

/// A property, or an alternative of groups of properties, in PG-Schema syntax.
fn property_expr(value: &PropertyValue) -> String {
    match value {
        PropertyValue::Property(key, type_spec) => format!("{key}: {}", type_spec_text(type_spec)),
        PropertyValue::OptionalProperty(key, type_spec) => {
            format!("OPTIONAL {key}: {}", type_spec_text(type_spec))
        },
        PropertyValue::OneOf(left, right) => format!("{} || {}", group(left), group(right)),
        PropertyValue::EachOf(_, _) => group(value),
        PropertyValue::Empty => String::new(),
    }
}

/// Several properties in parentheses, separated by commas.
fn group(value: &PropertyValue) -> String {
    let mut lines = Vec::new();
    collect_properties(value, &mut lines);
    if lines.len() == 1 {
        lines.remove(0)
    } else {
        format!("({})", lines.join(", "))
    }
}

fn type_spec_text(type_spec: &TypeSpec) -> String {
    type_text(type_spec.type_def())
}

fn type_text(t: &Type) -> String {
    match t {
        Type::ValueType(value_type) => value_type_text(value_type),
        Type::Conjunction(a, b) => format!("{} & {}", type_text(a), type_text(b)),
        Type::Disjunction(a, b) => format!("{} | {}", type_text(a), type_text(b)),
        Type::Cond(value_type, cond) => format!("{} CHECK {}", value_type_text(value_type), cond_text(cond, false)),
    }
}

fn value_type_text(value_type: &ValueType) -> String {
    match value_type {
        ValueType::Any => "ANY".to_owned(),
        ValueType::StringType(card) => format!("STRING{}", card_text(card)),
        ValueType::IntegerType(card) => format!("INTEGER{}", card_text(card)),
        ValueType::DateType(card) => format!("DATE{}", card_text(card)),
        ValueType::BoolType(card) => format!("BOOL{}", card_text(card)),
        ValueType::Intersection(a, b) => format!("{} & {}", value_type_text(a), value_type_text(b)),
        ValueType::Union(a, b) => format!("{} | {}", value_type_text(a), value_type_text(b)),
        ValueType::Cond(cond) => format!("CHECK {}", cond_text(cond, false)),
    }
}

fn card_text(card: &Card) -> String {
    match card {
        Card::One => String::new(),
        Card::ZeroOrOne => " ?".to_owned(),
        Card::ZeroOrMore => " *".to_owned(),
        Card::OneOrMore => " +".to_owned(),
        Card::Range(min, Max::Unbounded) => format!(" {{{min},*}}"),
        Card::Range(min, Max::Bounded(max)) => format!(" {{{min},{max}}}"),
    }
}

/// A condition in PG-Schema syntax. `nested` puts a compound condition in parentheses.
fn cond_text(cond: &BooleanExpr, nested: bool) -> String {
    let text = match cond {
        BooleanExpr::True => return "TRUE".to_owned(),
        BooleanExpr::False => return "FALSE".to_owned(),
        BooleanExpr::Equals(v) => return format!("= {}", value_text(v)),
        BooleanExpr::GreaterThan(v) => return format!("> {}", value_text(v)),
        BooleanExpr::LessThan(v) => return format!("< {}", value_text(v)),
        BooleanExpr::GreaterThanOrEqual(v) => return format!(">= {}", value_text(v)),
        BooleanExpr::LessThanOrEqual(v) => return format!("<= {}", value_text(v)),
        BooleanExpr::Regex(pattern) => return format!("REGEX \"{pattern}\""),
        BooleanExpr::And(a, b) => format!("{} AND {}", cond_text(a, true), cond_text(b, true)),
        BooleanExpr::Or(a, b) => format!("{} OR {}", cond_text(a, true), cond_text(b, true)),
        BooleanExpr::Not(a) => format!("NOT {}", cond_text(a, true)),
    };
    if nested { format!("({text})") } else { text }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(s) => format!("\"{s}\""),
        Value::Date(d) => format!("DATE \"{d}\""),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::pgs_builder::PgsBuilder;

    const DEMO: &str = r#"
CREATE NODE TYPE ( PersonType : Person {
    name: STRING ||
    ( givenName: STRING, familyName: STRING ),
    OPTIONAL birthdate: DATE
}) ;

CREATE NODE TYPE ( StudentType : @PersonType & Student {
    id: INTEGER | STRING,
    email: STRING CHECK REGEX "^[\w.-]+@[\w.-]+\.\w+$",
    aliases: STRING *
}) ;

CREATE NODE TYPE ( CourseType: Course {
    name: STRING,
    credits: INTEGER CHECK (> 3)
});

CREATE EDGE TYPE (:@PersonType)
                 -[KnowsType : Knows { since: INTEGER }]->
                 (:@PersonType);
CREATE EDGE TYPE (:@StudentType)
                 -[EnrolledInType : EnrolledIn { start: INTEGER, end: INTEGER }]->
                 (:@CourseType)
"#;

    fn diagram_of(schema: &str, config: PgVisualizationConfig) -> Diagram {
        let schema = PgsBuilder::new().parse_pgs(schema).unwrap();
        VisualPGSchema::from_schema(&schema, config).to_diagram()
    }

    fn diagram(config: PgVisualizationConfig) -> Diagram {
        diagram_of(DEMO, config)
    }

    fn box_titled<'d>(diagram: &'d Diagram, title: &str) -> &'d DiagramBox {
        diagram
            .boxes()
            .find(|b| b.title() == title)
            .unwrap_or_else(|| panic!("no box titled {title}"))
    }

    fn arrows(diagram: &Diagram, kind: ConnectorKind) -> Vec<(BoxId, BoxId)> {
        diagram
            .connectors()
            .filter(|c| c.kind() == kind)
            .map(|c| (c.source(), c.target()))
            .collect()
    }

    #[test]
    fn a_node_type_is_a_class_box_with_a_line_per_property() {
        let diagram = diagram(PgVisualizationConfig::default());
        let course = box_titled(&diagram, "CourseType : Course");
        assert_eq!(course.shape(), Shape::Class);
        assert_eq!(course.stereotype(), Some("pg_node"));
        assert_eq!(course.compartments(), ["name: STRING\ncredits: INTEGER CHECK > 3"]);
    }

    #[test]
    fn alternatives_and_optional_properties_keep_the_schema_syntax() {
        let diagram = diagram(PgVisualizationConfig::default());
        let person = box_titled(&diagram, "PersonType : Person");
        assert_eq!(
            person.compartments(),
            ["name: STRING || (givenName: STRING, familyName: STRING)\nOPTIONAL birthdate: DATE"]
        );
    }

    #[test]
    fn unions_checks_and_cardinalities_keep_the_schema_syntax() {
        let diagram = diagram(PgVisualizationConfig::default());
        let student = box_titled(&diagram, "StudentType : Student");
        assert_eq!(
            student.compartments(),
            [r#"id: INTEGER | STRING
email: STRING CHECK REGEX "^[\w.-]+@[\w.-]+\.\w+$"
aliases: STRING *"#]
        );
    }

    #[test]
    fn a_reference_in_the_labels_is_a_generalization() {
        let diagram = diagram(PgVisualizationConfig::default());
        let student = box_titled(&diagram, "StudentType : Student").id();
        let person = box_titled(&diagram, "PersonType : Person").id();
        assert_eq!(arrows(&diagram, ConnectorKind::Generalization), [(student, person)]);
    }

    #[test]
    fn an_edge_type_is_a_box_between_the_boxes_of_its_endpoints() {
        let diagram = diagram(PgVisualizationConfig::default());
        let enrolled = box_titled(&diagram, "EnrolledInType : EnrolledIn");
        assert_eq!(enrolled.stereotype(), Some("pg_edge"));
        assert_eq!(enrolled.compartments(), ["start: INTEGER\nend: INTEGER"]);
        let student = box_titled(&diagram, "StudentType : Student").id();
        let course = box_titled(&diagram, "CourseType : Course").id();
        let associations = arrows(&diagram, ConnectorKind::Association);
        assert!(associations.contains(&(student, enrolled.id())));
        assert!(associations.contains(&(enrolled.id(), course)));
        // Three node types and two edge types, and no box for the endpoints
        assert_eq!(diagram.boxes().count(), 5);
    }

    #[test]
    fn an_endpoint_without_a_reference_has_its_own_box() {
        let diagram = diagram_of(
            r#"CREATE NODE TYPE ( PersonType : Person { name: STRING }) ;
CREATE EDGE TYPE (:Person) -[KnowsType : knows]-> (:Person)"#,
            PgVisualizationConfig::default(),
        );
        let endpoint = box_titled(&diagram, "Person").id();
        let knows = box_titled(&diagram, "KnowsType : knows").id();
        assert_eq!(
            arrows(&diagram, ConnectorKind::Association),
            [(endpoint, knows), (knows, endpoint)]
        );
    }

    #[test]
    fn a_label_expression_keeps_its_parentheses() {
        let diagram = diagram_of(
            "CREATE NODE TYPE ( NodeType : (A | B) & (C | B))",
            PgVisualizationConfig::default(),
        );
        box_titled(&diagram, "NodeType : (A | B) & (C | B)");
    }

    #[test]
    fn the_type_names_can_be_hidden() {
        let diagram = diagram(PgVisualizationConfig::default().with_show_ids(false));
        box_titled(&diagram, "Course");
        box_titled(&diagram, "EnrolledIn");
    }

    #[test]
    fn the_plantuml_output_has_the_types() {
        let schema = PgsBuilder::new().parse_pgs(DEMO).unwrap();
        let mut out = Vec::new();
        VisualPGSchema::from_schema(&schema, PgVisualizationConfig::default())
            .as_plantuml(&mut out, &DiagramScope::all(), &rudof_viz::VizConfig::default())
            .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(r#"class "CourseType : Course""#), "{text}");
        assert!(text.contains(" -|> "), "{text}");
    }
}

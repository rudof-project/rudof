use crate::ir::{IRComponent, IRNodeExpr, IRPropertyShape, IRSchema, IRShape, IRTarget, OrderValue, ShapeLabelIdx};
use crate::types::{NodeKind, Target};
use crate::visualizer::shacl_visualization_config::{LOGICAL_STEREOTYPE, SHAPE_STEREOTYPE};
use crate::visualizer::{ShaclVisualizationConfig, ShaclVisualizerError};
use itertools::Itertools;
use prefixmap::PrefixMap;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::term::Object;
use rudof_viz::backends::plantuml::PlantUmlBackend;
use rudof_viz::{BoxId, Connector, ConnectorKind, Diagram, DiagramBox, DiagramRenderer, DiagramScope, Shape};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;

/// A SHACL shapes graph prepared to be drawn as a UML-like class diagram.
pub struct VisualShaclSchema<'a> {
    schema: &'a IRSchema,
    config: ShaclVisualizationConfig,
}

impl<'a> VisualShaclSchema<'a> {
    pub fn from_schema(schema: &'a IRSchema, config: ShaclVisualizationConfig) -> Self {
        VisualShaclSchema { schema, config }
    }

    /// Builds the diagram of the shapes graph.
    ///
    /// Each named shape and each shape with targets is a box. A property shape that a node shape
    /// uses is a line of that box. Other blank shapes get a box when another shape refers to them.
    pub fn to_diagram(&self) -> Diagram {
        let diagram = Diagram::new()
            .with_style_sheet(self.config.style_sheet())
            .with_hide_circles(true)
            .with_hide_empty_members(true);
        let mut builder = Builder {
            schema: self.schema,
            prefixmap: self.schema.prefix_map_for_messages(),
            diagram,
            boxes: HashMap::new(),
            pending: VecDeque::new(),
            next_id: 0,
        };
        let used_as_property: HashSet<ShapeLabelIdx> = self
            .schema
            .iter()
            .flat_map(|(_, shape)| shape.property_shapes().iter().copied())
            .collect();
        let mut top: Vec<(String, ShapeLabelIdx)> = self
            .schema
            .iter()
            .filter_map(|(id, shape)| {
                let idx = *self.schema.get_idx(id)?;
                let is_line = matches!(shape, IRShape::PropertyShape(_)) && used_as_property.contains(&idx);
                let drawn = !shape.targets().is_empty() || (matches!(id, Object::Iri(_)) && !is_line);
                drawn.then(|| (builder.title(id), idx))
            })
            .collect();
        top.sort();
        for (_, idx) in top {
            builder.shape_box(idx);
        }
        while let Some((idx, box_id)) = builder.pending.pop_front() {
            builder.fill(idx, box_id);
        }
        builder.diagram
    }

    /// Writes the diagram in PlantUML syntax, with the settings of `viz_config`.
    ///
    /// The diagram always has every shape: `mode` has no effect.
    pub fn as_plantuml<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), ShaclVisualizerError> {
        PlantUmlBackend::default()
            .with_config(viz_config.clone())
            .render(&self.to_diagram(), writer)?;
        Ok(())
    }

    /// Renders the diagram to an image with `engine`, with the settings of `viz_config`.
    ///
    /// `plantuml_path` is the PlantUML jar, which the PlantUML engine needs.
    /// The diagram always has every shape: `mode` has no effect.
    pub fn as_image<W: Write, P: AsRef<std::path::Path>>(
        &self,
        writer: &mut W,
        image_format: rudof_viz::ImageFormat,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
        plantuml_path: P,
    ) -> Result<(), ShaclVisualizerError> {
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

    /// Writes an interactive HTML page of the diagram, drawn with `engine`.
    ///
    /// The diagram always has every shape: `mode` has no effect.
    pub fn as_html<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), ShaclVisualizerError> {
        rudof_viz::render_html_with_config(&self.to_diagram(), engine, viz_config, writer)?;
        Ok(())
    }
}

/// An arrow from the box of a property shape, before its label is known.
struct Arrow {
    target: BoxId,
    /// The qualified cardinality of a `sh:qualifiedValueShape`, or the name of the parameter
    /// if the arrow is not about all the values. Other arrows show the cardinality of the
    /// property shape.
    qualified: Option<String>,
}

struct Builder<'s> {
    schema: &'s IRSchema,
    prefixmap: PrefixMap,
    diagram: Diagram,
    boxes: HashMap<ShapeLabelIdx, BoxId>,
    /// Shapes with a box id whose box is not built yet.
    pending: VecDeque<(ShapeLabelIdx, BoxId)>,
    next_id: usize,
}

impl Builder<'_> {
    fn new_id(&mut self) -> BoxId {
        let id = BoxId::new(self.next_id);
        self.next_id += 1;
        id
    }

    /// The box of a shape. The box is built later, so that shapes can refer to each other.
    fn shape_box(&mut self, idx: ShapeLabelIdx) -> BoxId {
        if let Some(id) = self.boxes.get(&idx) {
            return *id;
        }
        let id = self.new_id();
        self.boxes.insert(idx, id);
        self.pending.push_back((idx, id));
        id
    }

    /// The title of a shape box. Blank shapes have no title.
    fn title(&self, id: &Object) -> String {
        match id {
            Object::Iri(iri) => self.prefixmap.qualify(iri),
            _ => " ".to_owned(),
        }
    }

    fn fill(&mut self, idx: ShapeLabelIdx, box_id: BoxId) {
        let Some(shape) = self.schema.get_shape_from_idx(&idx) else {
            return;
        };
        let title = self.title(shape.id());
        let mut header = self.target_lines(shape.targets());
        let mut lines = Vec::new();
        match shape {
            IRShape::NodeShape(node_shape) => {
                for condition in node_shape.conditions().declared() {
                    let target = self.shape_box(*condition);
                    let arrow = Connector::new(box_id, target, ConnectorKind::Association);
                    self.diagram.add_connector(arrow.with_label("condition"));
                }
                for component in node_shape.components() {
                    if let Some(line) = self.node_component(box_id, component) {
                        header.push(line);
                    }
                }
                lines = self.property_lines(box_id, node_shape.property_shapes());
            },
            IRShape::PropertyShape(property_shape) => {
                lines.extend(self.property_line(box_id, property_shape).map(|(_, line)| line));
            },
        }
        let compartments = [header, lines]
            .into_iter()
            .filter(|part| !part.is_empty())
            .map(|part| part.join("\n"))
            .collect();
        self.diagram.add_box(
            DiagramBox::new(box_id, Shape::Class, title)
                .with_stereotype(SHAPE_STEREOTYPE)
                .with_compartments(compartments),
        );
    }

    /// The lines of some property shapes, in the order of `sh:order` and then of the text.
    fn property_lines(&mut self, owner: BoxId, property_shapes: &[ShapeLabelIdx]) -> Vec<String> {
        let mut lines: Vec<(Option<f64>, String)> = Vec::new();
        for idx in property_shapes {
            if let Some(IRShape::PropertyShape(property_shape)) = self.schema.get_shape_from_idx(idx) {
                lines.extend(self.property_line(owner, property_shape));
            }
        }
        lines.sort_by(|(o1, l1), (o2, l2)| match (o1, o2) {
            (Some(a), Some(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal).then_with(|| l1.cmp(l2)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => l1.cmp(l2),
        });
        lines.into_iter().map(|(_, line)| line).collect()
    }

    /// The line of a property shape in the box `owner`, as in `:name : xsd:string ?`.
    ///
    /// References to other shapes become arrows from `owner`. The line is left out when an arrow
    /// already shows everything that it would say.
    fn property_line(&mut self, owner: BoxId, property_shape: &IRPropertyShape) -> Option<(Option<f64>, String)> {
        let path = path_text(property_shape.path(), &self.prefixmap);
        let mut values = Vec::new();
        let mut params = Vec::new();
        let mut arrows = Vec::new();
        let (mut min, mut max) = (None, None);
        for condition in property_shape.conditions().declared() {
            arrows.push(Arrow {
                target: self.shape_box(*condition),
                qualified: Some("condition".to_owned()),
            });
        }
        for component in property_shape.components() {
            if let Some((name, members)) = logical_parts(component) {
                match self.logical(name, members) {
                    Ok(inline) => values.push(inline),
                    Err(target) => arrows.push(Arrow {
                        target,
                        qualified: None,
                    }),
                }
                continue;
            }
            match component {
                IRComponent::MinCount(c) => min = Some(c.min_count()),
                IRComponent::MaxCount(c) => max = Some(c.max_count()),
                IRComponent::Node(node) => arrows.push(Arrow {
                    target: self.shape_box(*node.shape()),
                    qualified: None,
                }),
                IRComponent::SomeValue(c) => arrows.push(Arrow {
                    target: self.shape_box(c.shape()),
                    qualified: Some("someValue".to_owned()),
                }),
                IRComponent::MemberShape(c) => arrows.push(Arrow {
                    target: self.shape_box(c.shape()),
                    qualified: Some("memberShape".to_owned()),
                }),
                IRComponent::QualifiedValueShape(q) => {
                    let min = q.qualified_min_count().unwrap_or(0);
                    let max = q.qualified_max_count().map_or("*".to_owned(), |max| max.to_string());
                    arrows.push(Arrow {
                        target: self.shape_box(*q.shape()),
                        qualified: Some(format!("qualified {min}-{max}")),
                    });
                },
                other => {
                    if let Some(value) = value_text(other, &self.prefixmap) {
                        values.push(value);
                    } else if let Some(param) = param_text(other, &self.prefixmap) {
                        params.push(param);
                    }
                },
            }
        }
        if !property_shape.property_shapes().is_empty() {
            let nested = self.new_id();
            let lines = self.property_lines(nested, property_shape.property_shapes());
            let compartments = if lines.is_empty() {
                vec![]
            } else {
                vec![lines.join("\n")]
            };
            self.diagram.add_box(
                DiagramBox::new(nested, Shape::Class, " ")
                    .with_stereotype(SHAPE_STEREOTYPE)
                    .with_compartments(compartments),
            );
            arrows.push(Arrow {
                target: nested,
                qualified: None,
            });
        }
        let card = card_text(min.unwrap_or(0), max);
        let carries_card = arrows.iter().any(|a| a.qualified.is_none());
        for arrow in arrows {
            let decoration = arrow.qualified.unwrap_or_else(|| card.clone());
            let mut connector =
                Connector::new(owner, arrow.target, ConnectorKind::Association).with_label(path.clone());
            if !decoration.is_empty() {
                connector = connector.with_target_decoration(decoration);
            }
            self.diagram.add_connector(connector);
        }
        if carries_card && values.is_empty() && params.is_empty() {
            return None;
        }
        let rest = [values.join(" "), card, params.join(" ")]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let order = property_shape.order().map(order_number);
        Some((order, format!("{path} : {rest}")))
    }

    /// The line of a component of a node shape, as in `closed=true`, or `None` if it is an arrow.
    fn node_component(&mut self, owner: BoxId, component: &IRComponent) -> Option<String> {
        if let Some((name, members)) = logical_parts(component) {
            return match self.logical(name, members) {
                Ok(inline) => Some(inline),
                Err(target) => {
                    self.diagram
                        .add_connector(Connector::new(owner, target, ConnectorKind::Association));
                    None
                },
            };
        }
        match component {
            IRComponent::Node(node) => {
                let target = self.shape_box(*node.shape());
                self.diagram
                    .add_connector(Connector::new(owner, target, ConnectorKind::Generalization));
                None
            },
            IRComponent::SomeValue(_) | IRComponent::MemberShape(_) => {
                let (label, idx) = match component {
                    IRComponent::SomeValue(c) => ("someValue", c.shape()),
                    IRComponent::MemberShape(c) => ("memberShape", c.shape()),
                    _ => return None,
                };
                let target = self.shape_box(idx);
                self.diagram
                    .add_connector(Connector::new(owner, target, ConnectorKind::Association).with_label(label));
                None
            },
            IRComponent::Class(_) | IRComponent::Datatype(_) | IRComponent::NodeKind(_) => {
                let name = match component {
                    IRComponent::Class(_) => "class",
                    IRComponent::Datatype(_) => "datatype",
                    _ => "nodeKind",
                };
                value_text(component, &self.prefixmap).map(|value| format!("{name}={value}"))
            },
            IRComponent::In(_) => value_text(component, &self.prefixmap).map(|value| format!("in={value}")),
            other => value_text(other, &self.prefixmap).or_else(|| param_text(other, &self.prefixmap)),
        }
    }

    /// A logical component, written inline as `xsd:string OR rdf:HTML` when every member is a
    /// blank shape with only a datatype, a class or a node kind. Otherwise, it is a box with an
    /// arrow to each member, and the result is the id of that box.
    fn logical(&mut self, name: &'static str, members: Vec<ShapeLabelIdx>) -> Result<String, BoxId> {
        let inline: Option<Vec<String>> = members.iter().map(|idx| self.simple_value(idx)).collect();
        match inline {
            Some(values) if name == "NOT" => Ok(format!("NOT {}", values.join(" "))),
            Some(values) => Ok(values.join(&format!(" {name} "))),
            None => {
                let id = self.new_id();
                self.diagram
                    .add_box(DiagramBox::new(id, Shape::Class, name).with_stereotype(LOGICAL_STEREOTYPE));
                for idx in members {
                    let target = self.shape_box(idx);
                    self.diagram
                        .add_connector(Connector::new(id, target, ConnectorKind::Association));
                }
                Err(id)
            },
        }
    }

    /// The text of a blank node shape that has only a datatype, a class or a node kind.
    fn simple_value(&self, idx: &ShapeLabelIdx) -> Option<String> {
        let IRShape::NodeShape(shape) = self.schema.get_shape_from_idx(idx)? else {
            return None;
        };
        if matches!(shape.id(), Object::Iri(_)) || !shape.targets().is_empty() || !shape.property_shapes().is_empty() {
            return None;
        }
        match shape.components().as_slice() {
            [component @ (IRComponent::Class(_) | IRComponent::Datatype(_) | IRComponent::NodeKind(_))] => {
                value_text(component, &self.prefixmap)
            },
            _ => None,
        }
    }

    /// One line per kind of target, as in `targetClass=:Person`.
    fn target_lines(&self, targets: &[IRTarget]) -> Vec<String> {
        let pm = &self.prefixmap;
        let mut groups: Vec<(&str, Vec<String>)> = [
            "targetNode",
            "targetClass",
            "targetSubjectsOf",
            "targetObjectsOf",
            "targetWhere",
        ]
        .into_iter()
        .map(|name| (name, Vec::new()))
        .collect();
        for target in targets {
            let (group, value) = match target {
                Target::Node(expr) => (0, node_expr_text(expr, pm)),
                Target::Class(class) => (1, class.show_qualified(pm)),
                Target::SubjectsOf(p) => (2, pm.qualify(p)),
                Target::ObjectsOf(p) => (3, pm.qualify(p)),
                Target::Where(shape) => (4, shape.show_qualified(pm)),
                // The class of an implicit class target is the shape itself, which is the title.
                _ => continue,
            };
            groups[group].1.push(value);
        }
        groups
            .into_iter()
            .filter(|(_, values)| !values.is_empty())
            .map(|(name, mut values)| {
                values.sort();
                format!("{name}={}", values.join(" "))
            })
            .collect()
    }
}

/// The name and the member shapes of `sh:or`, `sh:and`, `sh:xone` and `sh:not`.
fn logical_parts(component: &IRComponent) -> Option<(&'static str, Vec<ShapeLabelIdx>)> {
    match component {
        IRComponent::Or(c) => Some(("OR", c.shapes().clone())),
        IRComponent::And(c) => Some(("AND", c.shapes().clone())),
        IRComponent::Xone(c) => Some(("XONE", c.shapes().clone())),
        IRComponent::Not(c) => Some(("NOT", vec![*c.shape()])),
        _ => None,
    }
}

/// The text of a component that constrains the values themselves, as in `xsd:string` or `[:a :b]`.
fn value_text(component: &IRComponent, pm: &PrefixMap) -> Option<String> {
    Some(match component {
        IRComponent::Class(c) => c.classes().iter().map(|class| class.show_qualified(pm)).join(" OR "),
        IRComponent::Datatype(d) => d.datatypes().iter().map(|datatype| pm.qualify(datatype)).join(" OR "),
        IRComponent::NodeKind(k) => k.node_kinds().iter().map(node_kind_text).join(" OR "),
        IRComponent::In(i) => format!(
            "[{}]",
            i.values()
                .iter()
                .map(|v| v.show_qualified(pm))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        IRComponent::HasValue(v) => format!("hasValue={}", v.value().show_qualified(pm)),
        _ => return None,
    })
}

/// The text of any other component, as in `minLength=2` or `pattern="^a"`.
fn param_text(component: &IRComponent, pm: &PrefixMap) -> Option<String> {
    Some(match component {
        IRComponent::MinExclusive(c) => format!("minExclusive={}", c.min_exclusive().show_qualified(pm)),
        IRComponent::MaxExclusive(c) => format!("maxExclusive={}", c.max_exclusive().show_qualified(pm)),
        IRComponent::MinInclusive(c) => format!("minInclusive={}", c.min_inclusive().show_qualified(pm)),
        IRComponent::MaxInclusive(c) => format!("maxInclusive={}", c.max_inclusive().show_qualified(pm)),
        IRComponent::MinLength(c) => format!("minLength={}", c.min_length()),
        IRComponent::MaxLength(c) => format!("maxLength={}", c.max_length()),
        IRComponent::Pattern(c) => match c.flags() {
            Some(flags) => format!("pattern={:?} flags={flags:?}", c.pattern()),
            None => format!("pattern={:?}", c.pattern()),
        },
        IRComponent::UniqueLang(c) if c.unique_lang() => "uniqueLang=true".to_owned(),
        IRComponent::SingleLine(c) if c.single_line() => "singleLine=true".to_owned(),
        IRComponent::MinListLength(c) => format!("minListLength={}", c.min_list_length()),
        IRComponent::MaxListLength(c) => format!("maxListLength={}", c.max_list_length()),
        IRComponent::UniqueMembers(c) => format!("uniqueMembers={}", c.unique_members()),
        IRComponent::RootClass(c) => {
            format!(
                "rootClass={}",
                c.classes().iter().map(|class| pm.qualify(class)).join(" OR ")
            )
        },
        IRComponent::UniqueValuesFor(c) => {
            let properties = c.properties().iter().map(|property| pm.qualify(property));
            format!("uniqueValuesFor=[{}]", properties.collect::<Vec<_>>().join(" "))
        },
        IRComponent::LanguageIn(c) => format!(
            "languageIn=[{}]",
            c.langs().iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" ")
        ),
        IRComponent::Equals(c) => format!("equals={}", path_text(c.path(), pm)),
        IRComponent::Disjoint(c) => format!("disjoint={}", path_text(c.path(), pm)),
        IRComponent::LessThan(c) => format!("lessThan={}", path_text(c.path(), pm)),
        IRComponent::LessThanOrEquals(c) => format!("lessThanOrEquals={}", path_text(c.path(), pm)),
        IRComponent::SubsetOf(c) => format!("subsetOf={}", path_text(c.path(), pm)),
        IRComponent::Closed(c) if c.is_closed() => {
            let closed = if c.by_types() { "ByTypes" } else { "true" };
            if c.ignored_properties().is_empty() {
                format!("closed={closed}")
            } else {
                let ignored: Vec<_> = c.ignored_properties().iter().map(|p| pm.qualify(p)).collect();
                format!("closed={closed} ignoredProperties=[{}]", ignored.join(" "))
            }
        },
        IRComponent::Deactivated(_) => "deactivated".to_owned(),
        IRComponent::Expression(_) => "expression".to_owned(),
        IRComponent::NodeByExpression(_) => "nodeByExpression".to_owned(),
        IRComponent::BasicSparql(_) => "sparql".to_owned(),
        IRComponent::Custom(c) => {
            let arguments = c.arguments.iter();
            let text = arguments.map(|(p, value)| format!("{}={}", pm.qualify(&p.path), value.show_qualified(pm)));
            text.collect::<Vec<_>>().join(" ")
        },
        _ => return None,
    })
}

/// The cardinality as in the UML diagrams of ShEx schemas: `?`, `*`, `+`, `{m}` or `m-n`.
/// Exactly one is the default, and has no text.
fn card_text(min: usize, max: Option<usize>) -> String {
    match (min, max) {
        (1, Some(1)) => String::new(),
        (0, Some(1)) => "?".to_owned(),
        (0, None) => "*".to_owned(),
        (1, None) => "+".to_owned(),
        (m, Some(n)) if m == n => format!("{{{m}}}"),
        (m, Some(n)) => format!("{m}-{n}"),
        (m, None) => format!("{m}-*"),
    }
}

/// The names of the node kinds in the compact syntax of SHACL.
fn node_kind_text(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Iri => "IRI",
        NodeKind::Lit => "Literal",
        NodeKind::BNode => "BlankNode",
        NodeKind::BNodeOrIri => "BlankNodeOrIRI",
        NodeKind::BNodeOrLit => "BlankNodeOrLiteral",
        NodeKind::IriOrLit => "IRIOrLiteral",
        NodeKind::TripleTerm => "TripleTerm",
    }
}

/// A path in the syntax of SPARQL property paths, with prefixed names.
fn path_text(path: &SHACLPath, pm: &PrefixMap) -> String {
    let inner = |p: &SHACLPath| match p {
        SHACLPath::Sequence { .. } | SHACLPath::Alternative { .. } => format!("({})", path_text(p, pm)),
        _ => path_text(p, pm),
    };
    match path {
        SHACLPath::Predicate { pred } => pm.qualify(pred),
        SHACLPath::Inverse { path } => format!("^{}", inner(path)),
        SHACLPath::ZeroOrMore { path } => format!("{}*", inner(path)),
        SHACLPath::OneOrMore { path } => format!("{}+", inner(path)),
        SHACLPath::ZeroOrOne { path } => format!("{}?", inner(path)),
        SHACLPath::Sequence { paths } => paths
            .iter()
            .map(|p| match p {
                SHACLPath::Alternative { .. } => format!("({})", path_text(p, pm)),
                _ => path_text(p, pm),
            })
            .collect::<Vec<_>>()
            .join("/"),
        SHACLPath::Alternative { paths } => paths.iter().map(|p| path_text(p, pm)).collect::<Vec<_>>().join("|"),
    }
}

fn node_expr_text(expr: &IRNodeExpr, pm: &PrefixMap) -> String {
    match expr {
        IRNodeExpr::Iri(iri) => pm.qualify(iri.iri()),
        IRNodeExpr::Literal(lit) => lit.literal().show_qualified(pm),
        other => other.to_string(),
    }
}

fn order_number(order: &OrderValue) -> f64 {
    match order {
        OrderValue::Integer(n) => *n as f64,
        OrderValue::Decimal(d) => d.to_string().parse().unwrap_or(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualizer::shacl_visualization_config::{LOGICAL_STEREOTYPE, SHAPE_STEREOTYPE};
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;
    use rudof_viz::{ConnectorKind, DiagramBox};

    const PREFIXES: &str = r#"
prefix :       <http://example.org/>
prefix sh:     <http://www.w3.org/ns/shacl#>
prefix xsd:    <http://www.w3.org/2001/XMLSchema#>
prefix rdf:    <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
"#;

    fn diagram_of(shapes: &str) -> Diagram {
        let schema = IRSchema::from_str(
            &format!("{PREFIXES}{shapes}"),
            &RDFFormat::Turtle,
            None,
            &ReaderMode::default(),
        )
        .unwrap();
        VisualShaclSchema::from_schema(&schema, ShaclVisualizationConfig::default()).to_diagram()
    }

    fn box_titled<'d>(diagram: &'d Diagram, title: &str) -> &'d DiagramBox {
        diagram
            .boxes()
            .find(|b| b.title() == title)
            .unwrap_or_else(|| panic!("no box {title} in {diagram:?}"))
    }

    fn title_of(diagram: &Diagram, id: rudof_viz::BoxId) -> String {
        diagram.get_box(id).unwrap().title().to_owned()
    }

    #[test]
    fn a_node_shape_is_a_class_box_with_a_line_per_property_shape() {
        let diagram = diagram_of(
            r#"
:Person a sh:NodeShape ;
  sh:targetClass :Human ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] ;
  sh:property [ sh:path :age ; sh:datatype xsd:integer ; sh:maxCount 1 ] ;
  sh:property [ sh:path :email ; sh:nodeKind sh:IRI ] .
"#,
        );
        let person = box_titled(&diagram, ":Person");
        assert_eq!(person.stereotype(), Some(SHAPE_STEREOTYPE));
        assert_eq!(
            person.compartments(),
            [
                "targetClass=:Human".to_owned(),
                ":age : xsd:integer ?\n:email : IRI *\n:name : xsd:string".to_owned()
            ]
        );
        assert_eq!(diagram.boxes().count(), 1);
    }

    #[test]
    fn the_other_constraints_keep_the_compact_syntax() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ;
  sh:closed true ;
  sh:property [ sh:path :code ; sh:pattern "^[A-Z]+$" ; sh:minLength 2 ; sh:minCount 2 ; sh:maxCount 5 ] ;
  sh:property [ sh:path :color ; sh:in ( :red :green ) ; sh:minCount 1 ] ;
  sh:property [ sh:path :kind ; sh:hasValue :female ; sh:minCount 2 ; sh:maxCount 2 ] .
"#,
        );
        assert_eq!(
            box_titled(&diagram, ":S").compartments(),
            [
                "closed=true".to_owned(),
                ":code : 2-5 minLength=2 pattern=\"^[A-Z]+$\"\n:color : [:red :green] +\n:kind : hasValue=:female {2}"
                    .to_owned()
            ]
        );
    }

    #[test]
    fn complex_paths_keep_the_sparql_syntax() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ;
  sh:property [ sh:path [ sh:inversePath :parent ] ; sh:class :Person ] ;
  sh:property [ sh:path ( :address :city ) ; sh:datatype xsd:string ] ;
  sh:property [ sh:path [ sh:alternativePath ( :name :label ) ] ; sh:datatype xsd:string ] .
"#,
        );
        assert_eq!(
            box_titled(&diagram, ":S").compartments(),
            [":address/:city : xsd:string *\n:name|:label : xsd:string *\n^:parent : :Person *".to_owned()]
        );
    }

    #[test]
    fn a_node_reference_is_an_association_labelled_with_the_path() {
        let diagram = diagram_of(
            r#"
:Researcher a sh:NodeShape ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ] ;
  sh:property [ sh:path :birthPlace ; sh:node :Place ; sh:maxCount 1 ] ;
  sh:property [ sh:path :employer ; sh:node :Organization ] .
:Place a sh:NodeShape .
:Organization a sh:NodeShape .
"#,
        );
        assert_eq!(
            box_titled(&diagram, ":Researcher").compartments(),
            [":name : xsd:string *".to_owned()]
        );
        let mut arrows: Vec<_> = diagram
            .connectors()
            .map(|c| {
                (
                    title_of(&diagram, c.source()),
                    c.label().unwrap_or_default().to_owned(),
                    c.target_decoration().unwrap_or_default().to_owned(),
                    title_of(&diagram, c.target()),
                    c.kind(),
                )
            })
            .collect();
        arrows.sort_by(|a, b| a.1.cmp(&b.1));
        assert_eq!(
            arrows,
            [
                (
                    ":Researcher".to_owned(),
                    ":birthPlace".to_owned(),
                    "?".to_owned(),
                    ":Place".to_owned(),
                    ConnectorKind::Association
                ),
                (
                    ":Researcher".to_owned(),
                    ":employer".to_owned(),
                    "*".to_owned(),
                    ":Organization".to_owned(),
                    ConnectorKind::Association
                ),
            ]
        );
        assert_eq!(diagram.boxes().count(), 3);
    }

    #[test]
    fn a_node_reference_in_a_node_shape_is_a_generalization() {
        let diagram = diagram_of(
            r#"
:Student a sh:NodeShape ; sh:node :Person ;
  sh:property [ sh:path :school ; sh:datatype xsd:string ] .
:Person a sh:NodeShape .
"#,
        );
        let arrow = diagram.connectors().next().unwrap();
        assert_eq!(arrow.kind(), ConnectorKind::Generalization);
        assert_eq!(title_of(&diagram, arrow.source()), ":Student");
        assert_eq!(title_of(&diagram, arrow.target()), ":Person");
    }

    #[test]
    fn an_or_of_datatypes_stays_in_the_line() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ;
  sh:property [ sh:path :comment ; sh:or ( [ sh:datatype xsd:string ] [ sh:datatype rdf:HTML ] ) ] .
"#,
        );
        assert_eq!(
            box_titled(&diagram, ":S").compartments(),
            [":comment : xsd:string OR rdf:HTML *".to_owned()]
        );
        assert_eq!(diagram.boxes().count(), 1);
    }

    #[test]
    fn an_or_of_shapes_is_a_logical_box_with_an_arrow_to_each_shape() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ;
  sh:property [ sh:path :owner ; sh:or ( :Person :Organization ) ; sh:minCount 1 ] .
:Person a sh:NodeShape ; sh:property [ sh:path :name ; sh:datatype xsd:string ] .
:Organization a sh:NodeShape .
"#,
        );
        let or = box_titled(&diagram, "OR");
        assert_eq!(or.stereotype(), Some(LOGICAL_STEREOTYPE));
        let to_or = diagram.connectors().find(|c| c.target() == or.id()).unwrap();
        assert_eq!(title_of(&diagram, to_or.source()), ":S");
        assert_eq!(to_or.label(), Some(":owner"));
        assert_eq!(to_or.target_decoration(), Some("+"));
        let mut members: Vec<_> = diagram
            .connectors()
            .filter(|c| c.source() == or.id())
            .map(|c| title_of(&diagram, c.target()))
            .collect();
        members.sort();
        assert_eq!(members, [":Organization", ":Person"]);
        assert!(box_titled(&diagram, ":S").compartments().is_empty());
    }

    #[test]
    fn a_not_in_a_node_shape_is_a_logical_box_without_a_label() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ; sh:not :T .
:T a sh:NodeShape ; sh:property [ sh:path :p ; sh:minCount 1 ] .
"#,
        );
        let not = box_titled(&diagram, "NOT");
        let to_not = diagram.connectors().find(|c| c.target() == not.id()).unwrap();
        assert_eq!(title_of(&diagram, to_not.source()), ":S");
        assert_eq!(to_not.label(), None);
        let from_not = diagram.connectors().find(|c| c.source() == not.id()).unwrap();
        assert_eq!(title_of(&diagram, from_not.target()), ":T");
    }

    #[test]
    fn the_constraint_components_of_shacl_1_2_are_drawn() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ; sh:targetNode :a ; sh:uniqueValuesFor ( :id :name ) ; sh:someValue :R ; sh:condition :R ;
  sh:property [ sh:path :p ; sh:class ( :A :B ) ; sh:rootClass :C ; sh:memberShape :R ; sh:minListLength 1 ] .
:R a sh:NodeShape .
"#,
        );
        assert_eq!(
            box_titled(&diagram, ":S").compartments(),
            [
                "targetNode=:a\nuniqueValuesFor=[:id :name]".to_owned(),
                ":p : :A OR :B * minListLength=1 rootClass=:C".to_owned()
            ]
        );
        let mut arrows: Vec<_> = diagram
            .connectors()
            .map(|c| (c.label(), c.target_decoration(), title_of(&diagram, c.target())))
            .collect();
        arrows.sort();
        assert_eq!(
            arrows,
            [
                (Some(":p"), Some("memberShape"), ":R".to_owned()),
                (Some("condition"), None, ":R".to_owned()),
                (Some("someValue"), None, ":R".to_owned())
            ]
        );
    }

    #[test]
    fn a_qualified_value_shape_is_an_arrow_with_the_qualified_cardinality() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ;
  sh:targetNode :alice, :bob ;
  sh:property [ sh:path :parent ; sh:minCount 2 ; sh:maxCount 2 ;
                sh:qualifiedValueShape [ sh:path :gender ; sh:hasValue :female ] ;
                sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1 ] .
"#,
        );
        let s = box_titled(&diagram, ":S");
        assert_eq!(
            s.compartments(),
            ["targetNode=:alice :bob".to_owned(), ":parent : {2}".to_owned()]
        );
        let arrow = diagram.connectors().next().unwrap();
        assert_eq!(arrow.label(), Some(":parent"));
        assert_eq!(arrow.target_decoration(), Some("qualified 1-1"));
        let qualified = diagram.get_box(arrow.target()).unwrap();
        assert_eq!(qualified.title(), " ");
        assert_eq!(qualified.compartments(), [":gender : hasValue=:female *".to_owned()]);
    }

    #[test]
    fn a_property_shape_with_nested_property_shapes_points_to_an_anonymous_box() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ;
  sh:property [ sh:path :address ; sh:maxCount 1 ;
                sh:property [ sh:path :city ; sh:datatype xsd:string ] ] .
"#,
        );
        let arrow = diagram.connectors().next().unwrap();
        assert_eq!(arrow.label(), Some(":address"));
        assert_eq!(arrow.target_decoration(), Some("?"));
        let address = diagram.get_box(arrow.target()).unwrap();
        assert_eq!(address.compartments(), [":city : xsd:string *".to_owned()]);
    }

    #[test]
    fn a_property_shape_with_targets_has_its_own_box() {
        let diagram = diagram_of(
            r#"
:NameShape a sh:PropertyShape ; sh:targetClass :Person ; sh:path :name ; sh:datatype xsd:string .
"#,
        );
        assert_eq!(
            box_titled(&diagram, ":NameShape").compartments(),
            ["targetClass=:Person".to_owned(), ":name : xsd:string *".to_owned()]
        );
    }

    #[test]
    fn a_named_property_shape_used_by_a_node_shape_is_a_line() {
        let diagram = diagram_of(
            r#"
:S a sh:NodeShape ; sh:property :S-name .
:S-name sh:path :name ; sh:datatype xsd:string .
"#,
        );
        assert_eq!(diagram.boxes().count(), 1);
        assert_eq!(
            box_titled(&diagram, ":S").compartments(),
            [":name : xsd:string *".to_owned()]
        );
    }

    #[test]
    fn the_plantuml_output_has_the_shapes() {
        let schema = IRSchema::from_str(
            &format!("{PREFIXES}:S a sh:NodeShape ; sh:property [ sh:path :p ; sh:node :T ] .\n:T a sh:NodeShape ."),
            &RDFFormat::Turtle,
            None,
            &ReaderMode::default(),
        )
        .unwrap();
        let mut out = Vec::new();
        VisualShaclSchema::from_schema(&schema, ShaclVisualizationConfig::default())
            .as_plantuml(&mut out, &DiagramScope::All, &rudof_viz::VizConfig::default())
            .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("class \":S\""), "{text}");
        assert!(text.contains("class \":T\""), "{text}");
        assert!(text.contains(": :p"), "{text}");
    }
}

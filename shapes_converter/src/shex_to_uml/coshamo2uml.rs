use super::text::{Texts, cardinality};
use super::{ShEx2UmlConfig, ShEx2UmlError};
use coshamo::{
    Annotations, Cardinality, CoShaMo, NonAsserted, OrderedSet, Path, Property, Shape, ShapeLabel, TripleExpr,
    TripleTerm, ValueConstraint,
};
use prefixmap::PrefixMap;
use rudof_viz::{
    ArrowStyle, BoxId, Connector, ConnectorKind, Diagram, DiagramBox, DiagramScope, LineStyle, RenderError, StyleRule,
    StyleSheet, VizEngine, escape_markup,
};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;

/// The titles of the boxes that are not shapes.
pub(crate) const AND: &str = "AND";
pub(crate) const OR: &str = "OR";
pub(crate) const NOT: &str = "NOT";
pub(crate) const EACH_OF: &str = "EACH OF";
pub(crate) const ONE_OF: &str = "ONE OF";
/// The node of a triple that has reifiers.
pub(crate) const REIFIERS: &str = "{| |}";
/// The labels of the lines from a triple term to the constraints on its parts.
pub(crate) const PARTS: [&str; 3] = ["subject", "predicate", "object"];
pub(crate) const START: &str = "start";
/// The first words of some lines of a class.
pub(crate) const CLOSED: &str = "CLOSED";
pub(crate) const EXTRA: &str = "EXTRA";
pub(crate) const EXTENDS: &str = "EXTENDS";
/// The word before the non-asserted triples, as in ShEx.
pub(crate) const NON_ASSERTED: &str = "NONASSERTED";
pub(crate) const TARGET_CLASS: &str = "TARGET CLASS";
/// The stereotype of a shape that other shapes use, but that the model does not have.
pub(crate) const UNDEFINED: &str = "undefined";

/// Converts CoShaMo models to diagrams similar to UML class diagrams.
///
/// A shape is a class. A property is a line of the class, or an arrow if its values have another
/// shape. `AND`, `OR` and `NOT` are nodes with a line to each operand, but a small expression
/// without shapes is text. See [`ShEx2UmlConfig`]. The reifiers of an arrow are boxes with a dashed
/// line to it, as the association classes of UML. [`Uml2CoShaMo`](crate::Uml2CoShaMo) is the
/// opposite conversion.
pub struct CoShaMo2Uml {
    config: ShEx2UmlConfig,
    diagram: Diagram,
    prefixmap: PrefixMap,
    boxes: usize,
    classes: HashMap<ShapeLabel, BoxId>,
    /// The boxes by the name of their shape.
    names: HashMap<String, BoxId>,
    styles: BTreeSet<&'static str>,
}

/// The triples of a box: a shape without its constraint, or some triple expressions.
#[derive(Default)]
pub(crate) struct Body {
    pub closed: bool,
    pub closed_non_asserted: bool,
    pub extra: BTreeSet<Path>,
    pub extends: OrderedSet<ShapeLabel>,
    pub expressions: Vec<TripleExpr>,
}

impl Body {
    fn is_empty(&self) -> bool {
        !self.closed
            && !self.closed_non_asserted
            && self.extra.is_empty()
            && self.extends.is_empty()
            && self.expressions.is_empty()
    }
}

impl CoShaMo2Uml {
    pub fn new(config: &ShEx2UmlConfig) -> Self {
        CoShaMo2Uml {
            config: config.clone(),
            diagram: Diagram::new()
                .with_hide_empty_members(true)
                .with_hide_circles(true)
                .with_plain_links(true)
                .with_direction(*config.direction())
                .with_line_type(*config.line_type())
                .with_shadowing(config.shadowing())
                .with_class_skin(*config.class_skin()),
            prefixmap: PrefixMap::new(),
            boxes: 0,
            classes: HashMap::new(),
            names: HashMap::new(),
            styles: BTreeSet::new(),
        }
    }

    /// The diagram of the converted models.
    pub fn diagram(&self) -> Diagram {
        self.diagram.clone().with_style_sheet(self.style_sheet())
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

    fn scoped_diagram(&self, mode: &DiagramScope) -> Result<Diagram, ShEx2UmlError> {
        match mode {
            DiagramScope::All => Ok(self.diagram()),
            DiagramScope::Neighs(name) => match self.names.get(name) {
                Some(id) => Ok(self.diagram().scoped_by_id(*id)),
                None => Err(RenderError::BoxNotFound { title: name.clone() }.into()),
            },
        }
    }

    /// Adds the shapes of a model to the diagram.
    pub fn convert(&mut self, coshamo: &CoShaMo) -> Result<(), ShEx2UmlError> {
        self.prefixmap = coshamo.prefixmap().clone();
        for (alias, iri) in self.prefixmap.iter() {
            self.diagram.add_comment(format!("prefix {alias}: <{iri}>"));
        }
        for label in coshamo.shapes().keys() {
            let id = self.new_id();
            self.classes.insert(label.clone(), id);
        }
        for (label, shape) in coshamo.shapes() {
            self.add_class(label, shape);
        }
        if let Some(start) = coshamo.start() {
            let id = self.new_id();
            self.styles.insert(START);
            let b = DiagramBox::new(id, rudof_viz::Shape::Text, START).with_stereotype(START);
            self.diagram.add_box(b);
            let target = self.node(start);
            self.connect(id, target, ConnectorKind::Association);
        }
        Ok(())
    }

    fn new_id(&mut self) -> BoxId {
        self.boxes += 1;
        BoxId::new(self.boxes)
    }

    fn texts(&self) -> Texts<'_> {
        Texts::with_markup(&self.prefixmap, self.config.keyword_color())
    }

    fn connect(&mut self, source: BoxId, target: BoxId, kind: ConnectorKind) {
        self.diagram.add_connector(Connector::new(source, target, kind));
    }

    fn class_box(&mut self, label: &ShapeLabel, id: BoxId, annotations: &Annotations) -> DiagramBox {
        let (name, href) = match label {
            ShapeLabel::Iri(iri) => (self.prefixmap.qualify(iri), Some(iri.as_str())),
            ShapeLabel::BNode(_) => (label.to_string(), None),
        };
        let title = self.label(annotations).unwrap_or(&name);
        let b = DiagramBox::new(id, rudof_viz::Shape::Class, escape_markup(title));
        self.names.insert(name, id);
        match href {
            Some(href) => b.with_href(href),
            None => b,
        }
    }

    /// The label to write instead of a name.
    fn label<'a>(&self, annotations: &'a Annotations) -> Option<&'a str> {
        let mut labels = self.config.annotation_label().into_iter();
        let label = labels.find_map(|predicate| annotations.text(predicate));
        label.filter(|_| self.config.replace_iri_by_label())
    }

    fn add_class(&mut self, label: &ShapeLabel, shape: &Shape) {
        let id = match self.classes.get(label) {
            Some(id) => *id,
            None => self.new_id(),
        };
        let b = self.class_box(label, id, shape.annotations());
        let (constraints, mut bodies) = operands(shape);
        let (texts, nodes) = self.partition(constraints);
        let mut flags = Vec::new();
        if !shape.target_classes().is_empty() {
            let texts = self.texts();
            let classes = shape.target_classes().iter().map(|class| texts.iri(class));
            let line = std::iter::once(texts.keyword(TARGET_CLASS)).chain(classes);
            flags.push(line.collect::<Vec<_>>().join(" "));
        }
        if self.is_one_box(&texts, &nodes, &bodies) {
            let body = bodies.pop().unwrap_or_default();
            self.add_body(b, flags, &texts, &body);
            return;
        }
        if let ([], [ValueConstraint::TripleTerm(triple_term)], []) = (&texts[..], &nodes[..], &bodies[..]) {
            self.add_triple_term(b, flags, triple_term);
            return;
        }
        self.diagram.add_box(b.with_sections([flags]));
        let node = self.conjunction(&texts, &nodes, &bodies);
        self.connect(id, node, ConnectorKind::Line);
    }

    /// Whether the constraints on the node are text in the same box as its properties.
    fn is_one_box(&self, texts: &[ValueConstraint], nodes: &[ValueConstraint], bodies: &[Body]) -> bool {
        let is_small = self.config.collapse_expressions() || texts.is_empty() || bodies.is_empty();
        nodes.is_empty() && texts.len() <= 1 && bodies.len() <= 1 && is_small
    }

    /// The box of a class that other shapes use.
    fn referenced_class(&mut self, label: &ShapeLabel) -> BoxId {
        if let Some(id) = self.classes.get(label) {
            return *id;
        }
        let id = self.new_id();
        self.classes.insert(label.clone(), id);
        self.styles.insert(UNDEFINED);
        let b = self.class_box(label, id, &Annotations::default());
        self.diagram.add_box(b.with_stereotype(UNDEFINED));
        id
    }

    /// The constraints that are text, and the ones that need a node.
    fn partition(&self, constraints: Vec<ValueConstraint>) -> (Vec<ValueConstraint>, Vec<ValueConstraint>) {
        let (texts, nodes): (Vec<_>, Vec<_>) = constraints.into_iter().partition(|c| self.is_text(c));
        let all = ValueConstraint::and(texts.iter().cloned());
        if texts.len() > 1 && self.is_text(&all) {
            (vec![all], nodes)
        } else {
            (texts, nodes)
        }
    }

    /// Whether a constraint is text instead of nodes. A constraint with shapes never is.
    fn is_text(&self, constraint: &ValueConstraint) -> bool {
        is_atom(constraint)
            || self.config.collapse_expressions()
                && count_atoms(constraint).is_some_and(|n| n <= self.config.max_collapsed_operands())
    }

    /// The box of the values that satisfy a constraint.
    fn node(&mut self, constraint: &ValueConstraint) -> BoxId {
        if let ValueConstraint::Ref(label) = constraint {
            return self.referenced_class(label);
        }
        if self.is_text(constraint) {
            return self.untitled(std::slice::from_ref(constraint), &Body::default());
        }
        match constraint {
            ValueConstraint::Or(alternatives) => self.operator(OR, alternatives.iter()),
            ValueConstraint::Not(negated) => self.operator(NOT, [&**negated]),
            ValueConstraint::TripleTerm(triple_term) => {
                let id = self.new_id();
                let b = DiagramBox::new(id, rudof_viz::Shape::Untitled, "");
                self.add_triple_term(b, Vec::new(), triple_term);
                id
            },
            _ => {
                // The conjuncts can have one shape without a label, with its own operands
                let mut constraints = Vec::new();
                let mut bodies = Vec::new();
                for conjunct in constraint.conjuncts() {
                    match conjunct {
                        ValueConstraint::Shape(shape) => {
                            let (own, others) = operands(shape);
                            constraints.extend(own);
                            bodies.extend(others);
                        },
                        other => constraints.push(other.clone()),
                    }
                }
                let (texts, nodes) = self.partition(constraints);
                if self.is_one_box(&texts, &nodes, &bodies) {
                    return self.untitled(&texts, &bodies.pop().unwrap_or_default());
                }
                self.conjunction(&texts, &nodes, &bodies)
            },
        }
    }

    /// The node `AND`, or its operand if there is only one.
    fn conjunction(&mut self, texts: &[ValueConstraint], nodes: &[ValueConstraint], bodies: &[Body]) -> BoxId {
        let and = (texts.len() + nodes.len() + bodies.len() > 1).then(|| self.operator(AND, []));
        let mut last = None;
        for constraint in texts.iter().chain(nodes) {
            let operand = self.node(constraint);
            last = Some(operand);
            if let Some(and) = and {
                self.connect(and, operand, ConnectorKind::Line);
            }
        }
        for body in bodies {
            let operand = self.untitled(&[], body);
            last = Some(operand);
            if let Some(and) = and {
                self.connect(and, operand, ConnectorKind::Line);
            }
        }
        match and.or(last) {
            Some(id) => id,
            None => self.untitled(&[], &Body::default()),
        }
    }

    fn operator<'a>(&mut self, title: &'static str, operands: impl IntoIterator<Item = &'a ValueConstraint>) -> BoxId {
        let id = self.new_id();
        self.styles.insert(title);
        let shape = self.config.operator_style(title).shape.into();
        self.diagram
            .add_box(DiagramBox::new(id, shape, title).with_stereotype(style_name(title)));
        for operand in operands {
            let target = self.node(operand);
            self.connect(id, target, ConnectorKind::Line);
        }
        id
    }

    /// A box for a shape without a label.
    fn untitled(&mut self, texts: &[ValueConstraint], body: &Body) -> BoxId {
        let id = self.new_id();
        let b = DiagramBox::new(id, rudof_viz::Shape::Untitled, "");
        self.add_body(b, Vec::new(), texts, body);
        id
    }

    /// Adds a box with some triples: a line for each expression, or an arrow if it needs one.
    fn add_body(&mut self, b: DiagramBox, mut flags: Vec<String>, constraints: &[ValueConstraint], body: &Body) {
        let id = b.id();
        let texts = self.texts();
        flags.extend(texts.closed(body.closed, body.closed_non_asserted));
        flags.extend(texts.extra(&body.extra));
        let constraints = constraints.iter().map(|c| texts.constraint(c)).collect();
        let (lines, others): (Vec<_>, Vec<_>) = body.expressions.iter().partition(|e| self.is_line(e));
        let lines = lines
            .into_iter()
            .map(|e| texts.triple_expr(e, &|p| self.label(p.annotations())));
        let lines = lines.collect();
        self.diagram.add_box(b.with_sections([flags, constraints, lines]));
        for parent in &body.extends {
            let parent = self.referenced_class(parent);
            self.connect(id, parent, ConnectorKind::Generalization);
        }
        for expression in others {
            self.add_expression(id, expression);
        }
    }

    /// Adds a box with the text of a triple term. The parts with shapes are `.` in the text, and
    /// lines to other boxes.
    fn add_triple_term(&mut self, b: DiagramBox, flags: Vec<String>, triple_term: &TripleTerm) {
        let id = b.id();
        let mut text = triple_term.clone();
        let mut lines = Vec::new();
        let parts = [&mut text.subject, &mut text.predicate, &mut text.object];
        for (label, part) in PARTS.into_iter().zip(parts) {
            if !self.is_text(part) {
                lines.push((label, std::mem::take(part)));
            }
        }
        let text = self.texts().triple_term(&text);
        self.diagram.add_box(b.with_sections([flags, vec![text]]));
        for (label, part) in lines {
            let target = self.node(&part);
            let connector = Connector::new(id, target, ConnectorKind::Line);
            self.diagram.add_connector(connector.with_label(label));
        }
    }

    /// Whether the constraint on the triples is text. A list of blocks is a node if it has the name
    /// of a shape or too many constraints.
    fn is_triple_text(&self, property: &Property) -> bool {
        let Some(blocks) = property.reifiers() else {
            return true;
        };
        let atoms: Option<usize> = blocks.iter().map(|block| count_all_atoms(&block.reifier)).sum();
        blocks.is_empty()
            || self.config.collapse_expressions() && atoms.is_some_and(|n| n <= self.config.max_collapsed_operands())
    }

    fn is_line(&self, expression: &TripleExpr) -> bool {
        match expression {
            TripleExpr::Property(_, property) => self.is_text(property.value()) && self.is_triple_text(property),
            TripleExpr::EachOf(..) | TripleExpr::OneOf(..) => {
                self.config.collapse_expressions()
                    && expression.properties().len() <= self.config.max_collapsed_operands()
                    && expression
                        .properties()
                        .iter()
                        .all(|(_, p)| self.is_text(p.value()) && self.is_triple_text(p))
            },
        }
    }

    /// Adds an arrow for a property, and a node for a group.
    fn add_expression(&mut self, source: BoxId, expression: &TripleExpr) {
        match expression {
            TripleExpr::Property(path, property) => self.add_arrow(source, path, property),
            TripleExpr::EachOf(members, cardinality) => {
                let group = self.operator(EACH_OF, []);
                self.add_group(source, group, *cardinality);
                self.add_member(group, members.clone());
            },
            TripleExpr::OneOf(members, cardinality) => {
                let group = self.operator(ONE_OF, []);
                self.add_group(source, group, *cardinality);
                for member in members {
                    match member {
                        TripleExpr::EachOf(members, Cardinality::ONE) => self.add_member(group, members.clone()),
                        TripleExpr::Property(..) => self.add_member(group, vec![member.clone()]),
                        _ => self.add_expression(group, member),
                    }
                }
            },
        }
    }

    fn add_group(&mut self, source: BoxId, group: BoxId, count: Cardinality) {
        let mut connector = Connector::new(source, group, ConnectorKind::Line);
        if let Some(count) = cardinality(count) {
            connector = connector.with_target_decoration(count);
        }
        self.diagram.add_connector(connector);
    }

    fn add_member(&mut self, group: BoxId, expressions: Vec<TripleExpr>) {
        let body = Body {
            expressions,
            ..Body::default()
        };
        let member = self.untitled(&[], &body);
        self.connect(group, member, ConnectorKind::Line);
    }

    fn add_arrow(&mut self, source: BoxId, path: &Path, property: &Property) {
        let target = self.node(property.value());
        let texts = self.texts();
        let blocks = property.reifiers().unwrap_or_default();
        let text = texts.path(path, self.label(property.annotations()));
        let constraints = property.set_constraints().iter().map(|c| texts.set_constraint(c));
        let others = texts.reifiers(property).filter(|_| blocks.is_empty());
        let label: Vec<_> = std::iter::once(text).chain(others).chain(constraints).collect();
        let label = label.join(" ");
        let is_non_asserted = matches!(path, Path::NonAsserted(_));
        if blocks.is_empty() {
            let connector = Connector::new(source, target, ConnectorKind::Association).with_label(label);
            self.add_connector(connector, property.cardinality(), is_non_asserted);
            return;
        }
        let triple = self.operator(REIFIERS, []);
        let start = Connector::new(source, triple, ConnectorKind::Line).with_label(label);
        self.add_connector(start, Cardinality::ONE, is_non_asserted);
        let end = Connector::new(triple, target, ConnectorKind::Association);
        self.add_connector(end, property.cardinality(), is_non_asserted);
        for block in blocks {
            let reifier = self.node(&block.reifier);
            let line = Connector::new(triple, reifier, ConnectorKind::Line);
            self.add_connector(line, block.cardinality, true);
        }
    }

    fn add_connector(&mut self, mut connector: Connector, count: Cardinality, is_dashed: bool) {
        if let Some(count) = cardinality(count) {
            connector = connector.with_target_decoration(count);
        }
        if is_dashed {
            let style = ArrowStyle::default()
                .with_line_color(self.config.class_skin().arrow_color)
                .with_line_thickness(LineStyle::Dashed);
            connector = connector.with_style(style);
        }
        self.diagram.add_connector(connector);
    }

    /// The styles that the diagram uses.
    fn style_sheet(&self) -> StyleSheet {
        let mut sheet = StyleSheet::new();
        for title in &self.styles {
            let rule = StyleRule::new(&style_name(title));
            sheet.add_rule(match *title {
                START => rule.with_text_color(self.config.keyword_color()),
                UNDEFINED => rule.with_line_style(LineStyle::Dashed),
                _ => {
                    let style = self.config.operator_style(title);
                    let rule = rule
                        .with_background_color(style.background_color)
                        .with_line_color(style.line_color)
                        .with_text_color(style.text_color);
                    match rudof_viz::Shape::from(style.shape) {
                        rudof_viz::Shape::RoundedRectangle => rule.with_round_corner(20),
                        _ => rule,
                    }
                },
            });
        }
        sheet
    }
}

/// The stereotype for a title.
fn style_name(title: &str) -> String {
    if title == REIFIERS {
        return "reifiers".to_owned();
    }
    title.to_lowercase().replace(' ', "_")
}

/// The constraints on the node, and the shapes without them. Two constraints with a path in common
/// are in different shapes, because the expressions of one shape match different triples.
pub(crate) fn operands(shape: &Shape) -> (Vec<ValueConstraint>, Vec<Body>) {
    let constraints = shape.constraint().conjuncts().into_iter().cloned().collect();
    let mut bodies = Vec::new();
    for shape in shape.conjuncts() {
        let mut body = Body {
            closed: shape.closed(),
            closed_non_asserted: shape.closed_non_asserted(),
            extends: shape.extends().clone(),
            ..Body::default()
        };
        let mut paths: BTreeSet<Path> = shape.properties().keys().cloned().collect();
        let mut others = Vec::new();
        for expression in shape.members() {
            if let TripleExpr::Property(..) = expression {
                body.expressions.push(expression);
                continue;
            }
            let is_new = expression.paths().is_disjoint(&paths);
            let (rest, extra) = expression.split_extra();
            let expressions = match rest {
                TripleExpr::EachOf(members, Cardinality::ONE) => members,
                other => vec![other],
            };
            if is_new {
                paths.extend(expression.paths());
                body.expressions.extend(expressions);
                body.extra.extend(extra);
            } else {
                others.push(Body {
                    extra,
                    expressions,
                    ..Body::default()
                });
            }
        }
        if shape.closed() || shape.closed_non_asserted() {
            // A closed shape has the paths of all its expressions
            let missing: BTreeSet<_> = others
                .iter()
                .flat_map(|body| body.expressions.iter().flat_map(TripleExpr::paths))
                .filter(|path| match path {
                    Path::Predicate(_) => shape.closed(),
                    Path::NonAsserted(NonAsserted::Predicate(_) | NonAsserted::Except(_)) => {
                        shape.closed_non_asserted()
                    },
                    _ => false,
                })
                .filter(|path| !paths.contains(path))
                .collect();
            let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
            let missing = missing.into_iter();
            body.expressions
                .extend(missing.map(|path| TripleExpr::Property(path, any.clone())));
        }
        if !body.is_empty() {
            bodies.push(body);
        }
        bodies.extend(others);
    }
    (constraints, bodies)
}

/// Whether a constraint has no operators. The facets of a datatype are a part of it.
fn is_atom(constraint: &ValueConstraint) -> bool {
    match constraint {
        ValueConstraint::Ref(_) | ValueConstraint::Shape(_) | ValueConstraint::Not(_) => false,
        // `[ ]`
        ValueConstraint::Or(alternatives) => alternatives.is_empty(),
        ValueConstraint::TripleTerm(triple_term) => triple_term.parts().into_iter().all(is_atom),
        // `[ @ar--rtl ]`
        ValueConstraint::And(constraints) if is_language_with_direction(constraints) => true,
        ValueConstraint::And(constraints) => {
            let others = constraints.iter().filter(|c| !matches!(c, ValueConstraint::Facet(_)));
            let others: Vec<_> = others.collect();
            others.len() <= 1 && others.into_iter().all(is_atom)
        },
        _ => true,
    }
}

/// Whether a conjunction is only a language and its base direction.
pub(crate) fn is_language_with_direction(constraints: &OrderedSet<ValueConstraint>) -> bool {
    let has = |is: fn(&ValueConstraint) -> bool| constraints.iter().any(is);
    constraints.len() == 2
        && has(|c| matches!(c, ValueConstraint::Language(_)))
        && has(|c| matches!(c, ValueConstraint::Direction(_)))
}

/// The number of atoms in an expression and in its shapes. `None` if it has the name of a shape.
fn count_all_atoms(constraint: &ValueConstraint) -> Option<usize> {
    match constraint {
        ValueConstraint::Ref(_) => None,
        ValueConstraint::Not(negated) => count_all_atoms(negated),
        ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => {
            constraints.iter().map(count_all_atoms).sum()
        },
        ValueConstraint::TripleTerm(triple_term) => triple_term.parts().into_iter().map(count_all_atoms).sum(),
        ValueConstraint::Shape(shape) if !shape.extends().is_empty() => None,
        ValueConstraint::Shape(shape) => {
            let members = shape.members();
            let properties = members.iter().flat_map(TripleExpr::properties);
            let count = |c: &ValueConstraint| if c.is_any() { Some(0) } else { count_all_atoms(c) };
            let properties = properties.map(|(_, p)| Some(count_all_atoms(p.value())? + count(p.triple())?));
            Some(properties.sum::<Option<usize>>()? + count(shape.constraint())?)
        },
        _ => Some(1),
    }
}

/// The number of atoms in an expression. `None` if it has shapes.
fn count_atoms(constraint: &ValueConstraint) -> Option<usize> {
    match constraint {
        _ if is_atom(constraint) => Some(1),
        ValueConstraint::Not(negated) => count_atoms(negated),
        ValueConstraint::TripleTerm(triple_term) => {
            let parts = triple_term.parts().into_iter().filter(|part| !part.is_any());
            parts.map(count_atoms).sum()
        },
        ValueConstraint::And(constraints) => {
            let others = constraints.iter().filter(|c| !matches!(c, ValueConstraint::Facet(_)));
            others.map(count_atoms).sum()
        },
        ValueConstraint::Or(alternatives) => alternatives.iter().map(count_atoms).sum(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::outline;
    use rudof_viz::plain_text;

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
    fn the_lines_of_non_asserted_triples_and_reifiers_are_dashed() {
        let converter = converted(
            "prefix : <http://example.org/>
            :A { :p @:B ; NONASSERTED :q @:B ; :r @:B {| :s . |} ; NONASSERTED :t @:B {| :s . |} } :B { }",
        );
        let diagram = converter.diagram();
        let is_junction = |id| diagram.get_box(id).is_some_and(|b| plain_text(b.title()) == REIFIERS);
        let is_dashed = |c: &Connector| c.style().is_some_and(|s| s.line_thickness() == LineStyle::Dashed);
        let mut labels = Vec::new();
        for c in diagram.connectors() {
            if let Some(label) = c.label() {
                labels.push((plain_text(label), is_dashed(c)));
                continue;
            }
            // From the node of the triple to the value or to the reifier
            assert!(is_junction(c.source()));
            assert!(c.kind() == ConnectorKind::Association || is_dashed(c), "{c:?}");
        }
        labels.sort();
        let labels: Vec<_> = labels.iter().map(|(label, dashed)| (label.as_str(), *dashed)).collect();
        let expected = [
            ("NONASSERTED :q", true),
            ("NONASSERTED :t", true),
            (":p", false),
            (":r", false),
        ];
        assert_eq!(labels.len(), 4);
        assert!(expected.iter().all(|e| labels.contains(e)), "{labels:?}");
    }

    #[test]
    fn the_neighbours_are_at_the_other_side_of_an_operator() {
        let schema = "prefix : <http://example.org/>
            :A { :p @:B OR @:C } :B { :q . ; :r @:D } :C { } :D { } :E NOT { :r @:D }";
        let html = |shape: &str| html_of(&converted(schema), &DiagramScope::neighs(shape), VizEngine::D3);
        let has = |html: &str, shape: &str| html.contains(&format!("\"label\":\"{shape}\""));
        let a = html(":A");
        assert!(has(&a, ":B") && has(&a, ":C") && has(&a, "OR"), "{a}");
        assert!(!has(&a, ":D") && !has(&a, ":E"), "{a}");
        let e = html(":E");
        assert!(has(&e, "NOT") && has(&e, ":D") && !has(&e, ":B"), "{e}");
    }

    #[test]
    fn the_operators_have_the_configured_style() {
        let schema = "prefix : <http://example.org/> :A @:B AND { :p IRI OR BNODE } :B CLOSED { }";
        let source = |config: ShEx2UmlConfig| {
            let mut converter = CoShaMo2Uml::new(&config);
            converter.convert(&outline(schema)).unwrap();
            let mut out = Vec::new();
            let scope = DiagramScope::all();
            converter
                .as_plantuml(&mut out, &scope, &rudof_viz::VizConfig::default())
                .unwrap();
            String::from_utf8(out).unwrap()
        };
        let default = source(ShEx2UmlConfig::default());
        for expected in [
            "hexagon \"AND\" <<and>>",
            ".and {\nBackGroundColor #156082",
            "<color:#1F5F9F>CLOSED</color>",
            "IRI <color:#1F5F9F>OR</color> BNODE",
        ] {
            assert!(default.contains(expected), "{expected}: {default}");
        }
        let toml = "keyword_color = \"green\"\n[and]\nshape = \"ellipse\"\nbackground_color = \"red\"";
        let custom = source(rudof_config::TomlConfig::from_toml_str(toml).unwrap());
        for expected in [
            "usecase \"AND\" <<and>>",
            ".and {\nBackGroundColor Red",
            "<color:Green>CLOSED</color>",
        ] {
            assert!(custom.contains(expected), "{expected}: {custom}");
        }
    }

    #[test]
    fn a_label_can_replace_an_iri() {
        let source = "
prefixes: { ex: http://example.org/ }
shapes:
  ex:S: { label: My shape, properties: { ex:p: { label: My property }, ex:q: { shape: ex:S, label: My arrow } } }
";
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        let mut converter = CoShaMo2Uml::new(&ShEx2UmlConfig::default().with_replace_iri_by_label(true));
        converter.convert(&coshamo).unwrap();
        let diagram = converter.diagram();
        let b = diagram.boxes().next().unwrap();
        assert_eq!(b.title(), "My shape");
        assert_eq!(b.compartments(), ["[[http://example.org/p My property]] ."]);
        let label = diagram.connectors().next().and_then(Connector::label);
        assert_eq!(label, Some("[[http://example.org/q My arrow]]"));
        // The links have the names
        let again = crate::Uml2CoShaMo::new().convert(&diagram).unwrap();
        assert_eq!(again.shapes(), coshamo.shapes());
    }
}

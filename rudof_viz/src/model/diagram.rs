use crate::model::BoxId;
use crate::style::{ArrowStyle, Color, StyleSheet};
use serde::{Deserialize, Serialize};

/// Global default border/background/arrow colors for [`Shape::Class`] boxes, applied regardless
/// of stereotype (unlike [`crate::style::StyleSheet`], which styles boxes by matching stereotype).
///
/// Defaults to a neutral black-on-white look; a domain crate (e.g. `shapes_converter`'s
/// `ShEx2UmlConfig`) is expected to pick its own opinionated defaults on top of this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ClassSkin {
    pub border_color: Color,
    pub background_color: Color,
    pub arrow_color: Color,
}

impl Default for ClassSkin {
    fn default() -> Self {
        ClassSkin {
            border_color: Color::Black,
            background_color: Color::White,
            arrow_color: Color::Black,
        }
    }
}

/// The outline shape a box is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// A cloud, used by rudof for RDF triple terms that are not asserted.
    Cloud,
    /// A plain box, used for RDF nodes (IRIs, blank nodes, literals, asserted triples).
    #[default]
    Rectangle,
    /// A UML class box (title + attribute compartments), used for ShEx shapes.
    Class,
    /// An RDF triple term drawn as one compound box: the subject box, an arrow labeled with the
    /// predicate, and the object box. The parts are described by [`TripleParts`].
    Triple,
    /// A [`Shape::Class`] box without a title.
    Untitled,
    /// A box with an angle at each side.
    Hexagon,
    /// A box with curved sides.
    Barrel,
    Ellipse,
    /// A box with round corners.
    RoundedRectangle,
    /// A text without a border.
    Text,
    /// A figure around other boxes. See [`GroupParts`].
    Group,
}

impl Shape {
    /// Whether the box has compartments.
    pub fn is_class(self) -> bool {
        matches!(self, Shape::Class | Shape::Untitled)
    }
}

/// The outline of a [`Shape::Triple`] or a [`Shape::Group`] box. Backends that cannot draw a cloud around other boxes
/// fall back to a rectangle with rounded corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TripleOutline {
    #[default]
    Rectangle,
    Cloud,
}

/// The parts of a [`Shape::Triple`] box.
///
/// The subject and the object are other boxes of the same [`Diagram`]. A box can be part of
/// several triple boxes, and it is still one box. Backends that can only nest boxes use
/// [`Diagram::nesting`] to choose the triple box that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TripleParts {
    subject: BoxId,
    predicate: String,
    predicate_href: Option<String>,
    object: BoxId,
    outline: TripleOutline,
}

impl TripleParts {
    pub fn new(subject: BoxId, predicate: impl Into<String>, object: BoxId) -> Self {
        TripleParts {
            subject,
            predicate: predicate.into(),
            predicate_href: None,
            object,
            outline: TripleOutline::default(),
        }
    }

    #[must_use]
    pub fn with_predicate_href(mut self, href: impl Into<String>) -> Self {
        self.predicate_href = Some(href.into());
        self
    }

    #[must_use]
    pub fn with_outline(mut self, outline: TripleOutline) -> Self {
        self.outline = outline;
        self
    }

    pub fn subject(&self) -> BoxId {
        self.subject
    }

    pub fn predicate(&self) -> &str {
        &self.predicate
    }

    pub fn predicate_href(&self) -> Option<&str> {
        self.predicate_href.as_deref()
    }

    pub fn object(&self) -> BoxId {
        self.object
    }

    pub fn outline(&self) -> TripleOutline {
        self.outline
    }
}

/// The parts of a [`Shape::Group`] box: any number of other boxes of the same [`Diagram`]. A box
/// has one place, so it must be a member of one group only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GroupParts {
    members: Vec<BoxId>,
    outline: TripleOutline,
}

impl GroupParts {
    pub fn new(members: impl IntoIterator<Item = BoxId>) -> Self {
        GroupParts {
            members: members.into_iter().collect(),
            outline: TripleOutline::default(),
        }
    }

    #[must_use]
    pub fn with_outline(mut self, outline: TripleOutline) -> Self {
        self.outline = outline;
        self
    }

    pub fn members(&self) -> &[BoxId] {
        &self.members
    }

    pub fn outline(&self) -> TripleOutline {
        self.outline
    }
}

/// How a connector between two boxes should be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectorKind {
    /// A plain, labeled association between two boxes.
    #[default]
    Association,
    /// A generalization/inheritance arrow (e.g. ShEx `EXTENDS`).
    Generalization,
    /// A line without an arrow, for example from a logical operator to its operands.
    Line,
}

/// The layout direction of a diagram, when the backend supports one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    LeftToRight,
    #[default]
    TopToBottom,
}

/// The routing style used for connector lines, when the backend supports one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineType {
    Orthogonal,
    Polyline,
    #[default]
    Default,
}

/// How much of a diagram to render.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DiagramScope {
    /// Render every box and connector.
    #[default]
    All,
    /// Render only the given box (identified by its title) and its immediate neighbours.
    Neighs(String),
}

impl DiagramScope {
    pub fn all() -> DiagramScope {
        DiagramScope::All
    }

    pub fn neighs(title: &str) -> DiagramScope {
        DiagramScope::Neighs(title.to_owned())
    }
}

/// A single node in a [`Diagram`].
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramBox {
    id: BoxId,
    shape: Shape,
    title: String,
    href: Option<String>,
    /// Raw stereotype text inserted as PlantUML's `<<...>>`, e.g. `"uri"` (looked up in the
    /// diagram's [`StyleSheet`]) or a literal spot spec like `"(S,#FF7700)"`.
    stereotype: Option<String>,
    /// Pre-formatted attribute lines shown inside a [`Shape::Class`] box; ignored otherwise.
    compartments: Vec<String>,
    /// Whether the interactive engines draw a line between the compartments, as the others do.
    separators: bool,
    /// The parts of a [`Shape::Triple`] box; `None` for every other shape.
    triple: Option<TripleParts>,
    /// The parts of a [`Shape::Group`] box; `None` for every other shape.
    group: Option<GroupParts>,
    /// The triple or group box whose border has this box. See [`Diagram::host`].
    host: Option<BoxId>,
}

impl DiagramBox {
    pub fn new(id: BoxId, shape: Shape, title: impl Into<String>) -> Self {
        DiagramBox {
            id,
            shape,
            title: title.into(),
            href: None,
            stereotype: None,
            compartments: Vec::new(),
            separators: false,
            triple: None,
            group: None,
            host: None,
        }
    }

    /// A [`Shape::Triple`] box. Its title is empty: backends draw its parts instead.
    pub fn triple(id: BoxId, parts: TripleParts) -> Self {
        DiagramBox {
            triple: Some(parts),
            ..DiagramBox::new(id, Shape::Triple, "")
        }
    }

    /// A [`Shape::Group`] box. The interactive backends show its title when the pointer is over it.
    pub fn group(id: BoxId, title: impl Into<String>, parts: GroupParts) -> Self {
        DiagramBox {
            group: Some(parts),
            ..DiagramBox::new(id, Shape::Group, title)
        }
    }

    #[must_use]
    pub fn with_href(mut self, href: impl Into<String>) -> Self {
        self.href = Some(href.into());
        self
    }

    #[must_use]
    pub fn with_stereotype(mut self, stereotype: impl Into<String>) -> Self {
        self.stereotype = Some(stereotype.into());
        self
    }

    #[must_use]
    pub fn with_compartments(mut self, compartments: Vec<String>) -> Self {
        self.compartments = compartments;
        self
    }

    /// Sets one compartment for each section with lines, and a line between them in every engine.
    #[must_use]
    pub fn with_sections(mut self, sections: impl IntoIterator<Item = Vec<String>>) -> Self {
        let sections = sections.into_iter().filter(|lines| !lines.is_empty());
        self.compartments = sections.map(|lines| lines.join("\n")).collect();
        self.separators = true;
        self
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Puts this small box on the border of the triple or group box `host`. Its connectors then start and end
    /// at that border.
    #[must_use]
    pub fn with_host(mut self, host: BoxId) -> Self {
        self.host = Some(host);
        self
    }

    pub fn separators(&self) -> bool {
        self.separators
    }

    pub fn id(&self) -> BoxId {
        self.id
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn href(&self) -> Option<&str> {
        self.href.as_deref()
    }

    pub fn stereotype(&self) -> Option<&str> {
        self.stereotype.as_deref()
    }

    pub fn compartments(&self) -> &[String] {
        &self.compartments
    }

    /// The parts of a [`Shape::Triple`] box.
    pub fn triple_parts(&self) -> Option<&TripleParts> {
        self.triple.as_ref()
    }

    /// The parts of a [`Shape::Group`] box.
    pub fn group_parts(&self) -> Option<&GroupParts> {
        self.group.as_ref()
    }

    /// Whether other boxes can be inside this box: a triple or a group.
    pub fn is_container(&self) -> bool {
        self.triple.is_some() || self.group.is_some()
    }

    /// The outline of a triple or a group.
    pub fn outline(&self) -> Option<TripleOutline> {
        let triple = self.triple.as_ref().map(TripleParts::outline);
        triple.or(self.group.as_ref().map(GroupParts::outline))
    }

    /// The boxes that this box has as parts: the subject and the object of a triple, or the members
    /// of a group. A backend that can only nest boxes uses [`Diagram::held_boxes`].
    pub fn parts(&self) -> Vec<BoxId> {
        let triple = self.triple.iter().flat_map(|t| [t.subject, t.object]);
        let group = self.group.iter().flat_map(|g| g.members.iter().copied());
        triple.chain(group).collect()
    }

    /// Adds `offset` to all the ids.
    fn shift_ids(&mut self, offset: usize) {
        let shift = |id: &mut BoxId| *id = BoxId::new(id.as_usize() + offset);
        shift(&mut self.id);
        self.host.iter_mut().for_each(shift);
        if let Some(t) = &mut self.triple {
            shift(&mut t.subject);
            shift(&mut t.object);
        }
        self.group.iter_mut().flat_map(|g| &mut g.members).for_each(shift);
    }
}

/// An edge between two boxes in a [`Diagram`].
#[derive(Debug, Clone, PartialEq)]
pub struct Connector {
    source: BoxId,
    target: BoxId,
    kind: ConnectorKind,
    label: Option<String>,
    /// A short decoration shown near the target end, e.g. a cardinality like `"0..*"`.
    target_decoration: Option<String>,
    style: Option<ArrowStyle>,
    href: Option<String>,
}

impl Connector {
    pub fn new(source: BoxId, target: BoxId, kind: ConnectorKind) -> Self {
        Connector {
            source,
            target,
            kind,
            label: None,
            target_decoration: None,
            style: None,
            href: None,
        }
    }

    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_target_decoration(mut self, decoration: impl Into<String>) -> Self {
        self.target_decoration = Some(decoration.into());
        self
    }

    #[must_use]
    pub fn with_style(mut self, style: ArrowStyle) -> Self {
        self.style = Some(style);
        self
    }

    #[must_use]
    pub fn with_href(mut self, href: impl Into<String>) -> Self {
        self.href = Some(href.into());
        self
    }

    pub fn source(&self) -> BoxId {
        self.source
    }

    pub fn target(&self) -> BoxId {
        self.target
    }

    pub fn kind(&self) -> ConnectorKind {
        self.kind
    }

    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn target_decoration(&self) -> Option<&str> {
        self.target_decoration.as_deref()
    }

    pub fn style(&self) -> Option<&ArrowStyle> {
        self.style.as_ref()
    }

    pub fn href(&self) -> Option<&str> {
        self.href.as_deref()
    }
}

/// Where a backend that can only nest boxes draws each box. See [`Diagram::nesting`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Nesting {
    parents: std::collections::HashMap<BoxId, BoxId>,
    flat: std::collections::HashSet<BoxId>,
}

impl Nesting {
    /// The triple or group box that holds the box `id`.
    pub fn parent(&self, id: BoxId) -> Option<BoxId> {
        self.parents.get(&id).copied()
    }

    /// Whether the triple box `id` does not hold its subject and object. A backend draws it as a
    /// small box with arrows to them.
    pub fn is_flat(&self, id: BoxId) -> bool {
        self.flat.contains(&id)
    }
}

/// A technology-agnostic diagram: boxes, connectors between them, a style sheet, and a handful
/// of opt-in presentation hints backends may or may not honor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Diagram {
    boxes: Vec<DiagramBox>,
    connectors: Vec<Connector>,
    style_sheet: StyleSheet,
    direction: Option<Direction>,
    line_type: LineType,
    hide_empty_members: bool,
    hide_circles: bool,
    shadowing: Option<bool>,
    class_skin: Option<ClassSkin>,
    plain_links: bool,
    comments: Vec<String>,
}

impl Diagram {
    pub fn new() -> Self {
        Diagram::default()
    }

    pub fn add_box(&mut self, b: DiagramBox) {
        self.boxes.push(b);
    }

    pub fn add_connector(&mut self, c: Connector) {
        self.connectors.push(c);
    }

    #[must_use]
    pub fn with_style_sheet(mut self, style_sheet: StyleSheet) -> Self {
        self.style_sheet = style_sheet;
        self
    }

    #[must_use]
    pub fn with_direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    #[must_use]
    pub fn with_line_type(mut self, line_type: LineType) -> Self {
        self.line_type = line_type;
        self
    }

    #[must_use]
    pub fn with_hide_empty_members(mut self, hide: bool) -> Self {
        self.hide_empty_members = hide;
        self
    }

    #[must_use]
    pub fn with_hide_circles(mut self, hide: bool) -> Self {
        self.hide_circles = hide;
        self
    }

    #[must_use]
    pub fn with_shadowing(mut self, shadowing: bool) -> Self {
        self.shadowing = Some(shadowing);
        self
    }

    #[must_use]
    pub fn with_class_skin(mut self, skin: ClassSkin) -> Self {
        self.class_skin = Some(skin);
        self
    }

    /// Draws the links with the color of the other texts, so that the colors of the texts stand out.
    /// Only PlantUML draws the links in another color.
    #[must_use]
    pub fn with_plain_links(mut self, plain: bool) -> Self {
        self.plain_links = plain;
        self
    }

    pub fn plain_links(&self) -> bool {
        self.plain_links
    }

    /// Adds a comment to the source of the diagram. Only PlantUML writes it, and
    /// [`read_plantuml`](crate::read_plantuml) reads it.
    pub fn add_comment(&mut self, comment: impl Into<String>) {
        self.comments.push(comment.into());
    }

    pub fn comments(&self) -> &[String] {
        &self.comments
    }

    pub fn boxes(&self) -> impl Iterator<Item = &DiagramBox> {
        self.boxes.iter()
    }

    pub fn connectors(&self) -> impl Iterator<Item = &Connector> {
        self.connectors.iter()
    }

    /// An id that no box has.
    pub fn next_id(&self) -> BoxId {
        BoxId::new(self.boxes.iter().map(|b| b.id.as_usize() + 1).max().unwrap_or(0))
    }

    /// Adds the boxes and the connectors of `other`, with new ids. Returns the number to add to an id
    /// of `other` to get the new one.
    pub fn append(&mut self, other: Diagram) -> usize {
        let offset = self.next_id().as_usize();
        self.boxes.extend(other.boxes.into_iter().map(|mut b| {
            b.shift_ids(offset);
            b
        }));
        self.connectors.extend(other.connectors.into_iter().map(|mut c| {
            c.source = BoxId::new(c.source.as_usize() + offset);
            c.target = BoxId::new(c.target.as_usize() + offset);
            c
        }));
        offset
    }

    /// Replaces the box with this id, if it exists, with the result of `change`.
    pub fn change_box(&mut self, id: BoxId, change: impl FnOnce(DiagramBox) -> DiagramBox) {
        if let Some(b) = self.boxes.iter_mut().find(|b| b.id() == id) {
            *b = change(b.clone());
        }
    }

    /// The box with this id.
    pub fn get_box(&self, id: BoxId) -> Option<&DiagramBox> {
        self.boxes.iter().find(|b| b.id() == id)
    }

    /// Decides which boxes a backend can draw inside which [`Shape::Triple`] and [`Shape::Group`] boxes.
    ///
    /// A box is never drawn twice. The triple boxes are visited in insertion order. A triple box
    /// holds its subject and object if neither of them is held by another triple box, they are
    /// different boxes, and holding them makes no cycle. Otherwise the triple box is flat. A group box
    /// then holds its members that are not inside a triple box.
    pub fn nesting(&self) -> Nesting {
        let mut nesting = Nesting::default();
        for b in &self.boxes {
            let Some(t) = b.triple_parts() else { continue };
            let (s, o) = (t.subject(), t.object());
            let free = |id: BoxId| id != b.id() && !nesting.parents.contains_key(&id) && self.get_box(id).is_some();
            let mut ancestor = nesting.parent(b.id());
            let mut cycle = false;
            while let Some(a) = ancestor {
                if a == s || a == o {
                    cycle = true;
                    break;
                }
                ancestor = nesting.parent(a);
            }
            if s != o && free(s) && free(o) && !cycle {
                nesting.parents.insert(s, b.id());
                nesting.parents.insert(o, b.id());
            } else {
                nesting.flat.insert(b.id());
            }
        }
        for b in &self.boxes {
            let Some(group) = b.group_parts() else { continue };
            for member in group.members() {
                let mut around = Some(b.id());
                while around.is_some_and(|id| id != *member) {
                    around = around.and_then(|id| nesting.parent(id));
                }
                let is_around = around.is_some();
                if !is_around
                    && nesting.parent(*member).is_none()
                    && self.get_box(*member).is_some_and(|m| self.host_of(m).is_none())
                {
                    nesting.parents.insert(*member, b.id());
                }
            }
        }
        nesting
    }

    /// The boxes that the `nesting` puts directly inside the triple or group box `id`.
    pub fn held_boxes<'a>(&'a self, nesting: &Nesting, id: BoxId) -> Vec<&'a DiagramBox> {
        let parts = self.get_box(id).map(DiagramBox::parts).unwrap_or_default();
        let held = parts.into_iter().filter(|part| nesting.parent(*part) == Some(id));
        held.filter_map(|part| self.get_box(part)).collect()
    }

    /// The triple or group box whose border has the box `id`. Only these boxes can have other boxes on its
    /// border, so a box with any other host is a normal box.
    pub fn host(&self, id: BoxId) -> Option<BoxId> {
        self.host_of(self.get_box(id)?)
    }

    fn host_of(&self, b: &DiagramBox) -> Option<BoxId> {
        let host = b.host?;
        self.get_box(host)?.is_container().then_some(host)
    }

    /// The boxes on the border of the triple or group box `id`, in insertion order.
    pub fn attached_boxes(&self, id: BoxId) -> impl Iterator<Item = &DiagramBox> {
        self.boxes
            .iter()
            .filter(move |b| b.host == Some(id) && self.host_of(b).is_some())
    }

    /// The boxes that the `nesting` does not put inside another box and that are not on the border
    /// of one, in insertion order.
    pub fn top_level_boxes<'a>(&'a self, nesting: &'a Nesting) -> impl Iterator<Item = &'a DiagramBox> {
        self.boxes
            .iter()
            .filter(move |b| nesting.parent(b.id()).is_none() && self.host_of(b).is_none())
    }

    pub fn style_sheet(&self) -> &StyleSheet {
        &self.style_sheet
    }

    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }

    pub fn line_type(&self) -> LineType {
        self.line_type
    }

    pub fn hide_empty_members(&self) -> bool {
        self.hide_empty_members
    }

    pub fn hide_circles(&self) -> bool {
        self.hide_circles
    }

    pub fn shadowing(&self) -> Option<bool> {
        self.shadowing
    }

    pub fn class_skin(&self) -> Option<ClassSkin> {
        self.class_skin
    }

    /// Restricts this diagram to the given [`DiagramScope`]: `All` returns a clone of `self`,
    /// `Neighs(title)` keeps only the box with that exact title, its direct neighbours (as
    /// connector source/target), and the connectors between them.
    ///
    /// Matching by title is a convenience for simple callers; a domain layer that already knows
    /// the target box's [`BoxId`] (e.g. because it resolved a name through its own lookup table)
    /// should prefer [`Self::scoped_by_id`], which cannot be confused by two boxes sharing a
    /// display title.
    #[must_use]
    pub fn scoped(&self, scope: &DiagramScope) -> Diagram {
        let DiagramScope::Neighs(title) = scope else {
            return self.clone();
        };
        match self.boxes.iter().find(|b| b.title() == title).map(DiagramBox::id) {
            Some(target_id) => self.scoped_by_id(target_id),
            None => Diagram {
                boxes: Vec::new(),
                connectors: Vec::new(),
                ..self.clone_settings()
            },
        }
    }

    /// Restricts this diagram to the box identified by `target_id`, its direct neighbours (as
    /// connector source/target), and the connectors between them.
    ///
    /// The nodes without a name of their own, such as a logical operator, are a part of the
    /// connector: the result also has the boxes at the other side of them.
    #[must_use]
    pub fn scoped_by_id(&self, target_id: BoxId) -> Diagram {
        let is_part = |id| {
            let shape = self.get_box(id).map(DiagramBox::shape);
            shape.is_some_and(|shape| {
                matches!(
                    shape,
                    Shape::Untitled | Shape::Hexagon | Shape::Barrel | Shape::Ellipse | Shape::RoundedRectangle
                )
            })
        };
        let mut keep: std::collections::HashSet<BoxId> = std::collections::HashSet::new();
        let mut kept_connectors = std::collections::BTreeSet::new();
        keep.insert(target_id);
        let mut reached = vec![target_id];
        while let Some(id) = reached.pop() {
            let ends = self.connectors.iter().enumerate();
            for (i, c) in ends.filter(|(_, c)| c.source() == id || c.target() == id) {
                kept_connectors.insert(i);
                for end in [c.source(), c.target()] {
                    if keep.insert(end) && is_part(end) {
                        reached.push(end);
                    }
                }
            }
        }
        let connectors = kept_connectors
            .into_iter()
            .filter_map(|i| self.connectors.get(i).cloned());
        let neigh_connectors: Vec<Connector> = connectors.collect();
        // An attached box needs its triple box, and a triple box the boxes inside it, at any depth.
        let hosts: Vec<BoxId> = keep.iter().filter_map(|id| self.host(*id)).collect();
        keep.extend(hosts);
        let mut pending: Vec<BoxId> = keep.iter().copied().collect();
        while let Some(id) = pending.pop() {
            for part in self.get_box(id).map(DiagramBox::parts).unwrap_or_default() {
                if keep.insert(part) {
                    pending.push(part);
                }
            }
        }
        let boxes = self.boxes.iter().filter(|b| keep.contains(&b.id())).cloned().collect();
        Diagram {
            boxes,
            connectors: neigh_connectors,
            ..self.clone_settings()
        }
    }

    fn clone_settings(&self) -> Diagram {
        Diagram {
            boxes: Vec::new(),
            connectors: Vec::new(),
            style_sheet: self.style_sheet.clone(),
            direction: self.direction,
            line_type: self.line_type,
            hide_empty_members: self.hide_empty_members,
            hide_circles: self.hide_circles,
            shadowing: self.shadowing,
            class_skin: self.class_skin,
            plain_links: self.plain_links,
            comments: self.comments.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_diagram() -> Diagram {
        let mut d = Diagram::new();
        d.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        d.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "B"));
        d.add_box(DiagramBox::new(BoxId::new(2), Shape::Rectangle, "C"));
        d.add_connector(Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association).with_label("knows"));
        d
    }

    #[test]
    fn new_diagram_is_empty() {
        let d = Diagram::new();
        assert_eq!(d.boxes().count(), 0);
        assert_eq!(d.connectors().count(), 0);
        assert!(d.style_sheet().is_empty());
    }

    #[test]
    fn scope_all_keeps_everything() {
        let d = sample_diagram();
        let scoped = d.scoped(&DiagramScope::all());
        assert_eq!(scoped.boxes().count(), 3);
        assert_eq!(scoped.connectors().count(), 1);
    }

    #[test]
    fn scope_neighs_keeps_only_target_and_neighbours() {
        let d = sample_diagram();
        let scoped = d.scoped(&DiagramScope::neighs("A"));
        let titles: std::collections::HashSet<_> = scoped.boxes().map(DiagramBox::title).collect();
        assert_eq!(titles, std::collections::HashSet::from(["A", "B"]));
        assert_eq!(scoped.connectors().count(), 1);
    }

    #[test]
    fn scope_neighs_of_unknown_title_is_empty() {
        let d = sample_diagram();
        let scoped = d.scoped(&DiagramScope::neighs("does-not-exist"));
        assert_eq!(scoped.boxes().count(), 0);
        assert_eq!(scoped.connectors().count(), 0);
    }

    #[test]
    fn scoped_by_id_matches_scoped_by_title() {
        let d = sample_diagram();
        let by_id = d.scoped_by_id(BoxId::new(0));
        let by_title = d.scoped(&DiagramScope::neighs("A"));
        assert_eq!(by_id, by_title);
    }

    #[test]
    fn scoped_by_id_is_precise_even_with_duplicate_titles() {
        let mut d = Diagram::new();
        d.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "Same"));
        d.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "Same"));
        d.add_box(DiagramBox::new(BoxId::new(2), Shape::Rectangle, "Neighbour"));
        d.add_connector(Connector::new(BoxId::new(1), BoxId::new(2), ConnectorKind::Association));

        let scoped = d.scoped_by_id(BoxId::new(1));
        let ids: std::collections::HashSet<_> = scoped.boxes().map(DiagramBox::id).collect();
        assert_eq!(ids, std::collections::HashSet::from([BoxId::new(1), BoxId::new(2)]));
    }

    #[test]
    fn box_builder_sets_optional_fields() {
        let b = DiagramBox::new(BoxId::new(0), Shape::Class, "Person")
            .with_href("http://example.org/Person")
            .with_stereotype("(S,#FF7700)")
            .with_compartments(vec![":name xsd:string".to_owned()]);
        assert_eq!(b.title(), "Person");
        assert_eq!(b.href(), Some("http://example.org/Person"));
        assert_eq!(b.stereotype(), Some("(S,#FF7700)"));
        assert_eq!(b.compartments(), &[":name xsd:string".to_owned()]);
    }

    #[test]
    fn preamble_hints_default_to_off() {
        let d = Diagram::new();
        assert_eq!(d.direction(), None);
        assert_eq!(d.line_type(), LineType::Default);
        assert!(!d.hide_empty_members());
        assert!(!d.hide_circles());
        assert_eq!(d.shadowing(), None);
        assert_eq!(d.class_skin(), None);
    }

    #[test]
    fn preamble_hints_can_be_set() {
        let d = Diagram::new()
            .with_direction(Direction::TopToBottom)
            .with_line_type(LineType::Polyline)
            .with_hide_empty_members(true)
            .with_hide_circles(true)
            .with_shadowing(true)
            .with_class_skin(ClassSkin {
                border_color: Color::Black,
                background_color: Color::LightBlue,
                arrow_color: Color::Black,
            });
        assert_eq!(d.direction(), Some(Direction::TopToBottom));
        assert_eq!(d.line_type(), LineType::Polyline);
        assert!(d.hide_empty_members());
        assert!(d.hide_circles());
        assert_eq!(d.shadowing(), Some(true));
        assert_eq!(
            d.class_skin(),
            Some(ClassSkin {
                border_color: Color::Black,
                background_color: Color::LightBlue,
                arrow_color: Color::Black
            })
        );
    }

    /// `:alice :knows :bob` as a triple box with id 2, and an outside box 3 that points to it.
    fn triple_diagram() -> Diagram {
        let mut d = Diagram::new();
        d.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, ":alice"));
        d.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, ":bob"));
        d.add_box(DiagramBox::triple(
            BoxId::new(2),
            TripleParts::new(BoxId::new(0), ":knows", BoxId::new(1)).with_outline(TripleOutline::Cloud),
        ));
        d.add_box(DiagramBox::new(BoxId::new(3), Shape::Rectangle, ":belief"));
        d.add_connector(Connector::new(BoxId::new(3), BoxId::new(2), ConnectorKind::Association).with_label("reifies"));
        d
    }

    #[test]
    fn a_triple_box_holds_its_subject_predicate_and_object() {
        let d = triple_diagram();
        let triple = d.get_box(BoxId::new(2)).unwrap();
        assert_eq!(triple.shape(), Shape::Triple);
        let parts = triple.triple_parts().unwrap();
        assert_eq!(parts.subject(), BoxId::new(0));
        assert_eq!(parts.predicate(), ":knows");
        assert_eq!(parts.predicate_href(), None);
        assert_eq!(parts.object(), BoxId::new(1));
        assert_eq!(parts.outline(), TripleOutline::Cloud);
        assert_eq!(d.get_box(BoxId::new(0)).unwrap().triple_parts(), None);
    }

    #[test]
    fn the_subject_and_object_of_a_triple_are_nested_in_it() {
        let d = triple_diagram();
        let nesting = d.nesting();
        assert_eq!(nesting.parent(BoxId::new(0)), Some(BoxId::new(2)));
        assert_eq!(nesting.parent(BoxId::new(1)), Some(BoxId::new(2)));
        assert_eq!(nesting.parent(BoxId::new(2)), None);
        assert!(!nesting.is_flat(BoxId::new(2)));
        let top: Vec<_> = d.top_level_boxes(&nesting).map(DiagramBox::id).collect();
        assert_eq!(top, vec![BoxId::new(2), BoxId::new(3)]);
    }

    /// `:timbl` is the subject of two triple boxes, as in `:timbl :employer :CERN` and
    /// `:timbl :award :PA`.
    fn shared_subject_diagram() -> Diagram {
        let mut d = Diagram::new();
        d.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, ":timbl"));
        d.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, ":CERN"));
        d.add_box(DiagramBox::new(BoxId::new(2), Shape::Rectangle, ":PA"));
        d.add_box(DiagramBox::triple(
            BoxId::new(3),
            TripleParts::new(BoxId::new(0), ":employer", BoxId::new(1)),
        ));
        d.add_box(DiagramBox::triple(
            BoxId::new(4),
            TripleParts::new(BoxId::new(0), ":award", BoxId::new(2)),
        ));
        d
    }

    #[test]
    fn a_box_in_two_triples_is_nested_in_the_first_and_the_second_is_flat() {
        let d = shared_subject_diagram();
        let nesting = d.nesting();
        assert_eq!(nesting.parent(BoxId::new(0)), Some(BoxId::new(3)));
        assert_eq!(nesting.parent(BoxId::new(1)), Some(BoxId::new(3)));
        assert_eq!(nesting.parent(BoxId::new(2)), None);
        assert!(!nesting.is_flat(BoxId::new(3)));
        assert!(nesting.is_flat(BoxId::new(4)));
        let top: Vec<_> = d.top_level_boxes(&nesting).map(DiagramBox::id).collect();
        assert_eq!(top, vec![BoxId::new(2), BoxId::new(3), BoxId::new(4)]);
    }

    #[test]
    fn a_triple_with_the_same_subject_and_object_is_flat() {
        let mut d = Diagram::new();
        d.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, ":alice"));
        d.add_box(DiagramBox::triple(
            BoxId::new(1),
            TripleParts::new(BoxId::new(0), ":knows", BoxId::new(0)),
        ));
        let nesting = d.nesting();
        assert!(nesting.is_flat(BoxId::new(1)));
        assert_eq!(nesting.parent(BoxId::new(0)), None);
    }

    #[test]
    fn a_triple_that_contains_itself_is_flat() {
        let mut d = Diagram::new();
        d.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, ":alice"));
        d.add_box(DiagramBox::triple(
            BoxId::new(1),
            TripleParts::new(BoxId::new(0), ":knows", BoxId::new(2)),
        ));
        d.add_box(DiagramBox::triple(
            BoxId::new(2),
            TripleParts::new(BoxId::new(1), ":says", BoxId::new(3)),
        ));
        d.add_box(DiagramBox::new(BoxId::new(3), Shape::Rectangle, ":bob"));
        let nesting = d.nesting();
        assert_eq!(nesting.parent(BoxId::new(2)), Some(BoxId::new(1)));
        assert!(nesting.is_flat(BoxId::new(2)));
        assert_eq!(nesting.parent(BoxId::new(3)), None);
    }

    #[test]
    fn scoping_to_a_triple_keeps_the_boxes_inside_it() {
        let d = triple_diagram();
        let scoped = d.scoped_by_id(BoxId::new(3));
        let ids: std::collections::HashSet<_> = scoped.boxes().map(DiagramBox::id).collect();
        assert_eq!(ids, std::collections::HashSet::from([0, 1, 2, 3].map(BoxId::new)));
    }

    #[test]
    fn connector_builder_sets_optional_fields() {
        let c = Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Generalization)
            .with_label("worksFor")
            .with_target_decoration("0..*")
            .with_href("http://example.org/worksFor");
        assert_eq!(c.kind(), ConnectorKind::Generalization);
        assert_eq!(c.label(), Some("worksFor"));
        assert_eq!(c.target_decoration(), Some("0..*"));
        assert_eq!(c.href(), Some("http://example.org/worksFor"));
    }

    #[test]
    fn an_attached_box_is_not_a_top_level_box() {
        let d = crate::backends::fixtures::attached_diagram();
        let nesting = d.nesting();
        let top: Vec<_> = d.top_level_boxes(&nesting).map(DiagramBox::id).collect();
        assert_eq!(top, [2, 3, 4].map(BoxId::new));
        let attached: Vec<_> = d.attached_boxes(BoxId::new(4)).map(DiagramBox::id).collect();
        assert_eq!(attached, [5, 6].map(BoxId::new));
        assert_eq!(d.host(BoxId::new(5)), Some(BoxId::new(4)));
        assert_eq!(d.host(BoxId::new(0)), None);
    }

    /// Only a triple box has a border where the backends can put other boxes
    #[test]
    fn a_box_whose_host_is_not_a_triple_box_is_a_normal_box() {
        let mut d = sample_diagram();
        for (id, host) in [(3, 0), (4, 99)] {
            d.add_box(DiagramBox::new(BoxId::new(id), Shape::Hexagon, "").with_host(BoxId::new(host)));
            assert_eq!(d.host(BoxId::new(id)), None);
        }
        assert_eq!(d.top_level_boxes(&d.nesting()).count(), 5);
    }

    #[test]
    fn the_scope_of_an_attached_box_has_its_triple_box() {
        let d = crate::backends::fixtures::attached_diagram();
        let scoped = d.scoped_by_id(BoxId::new(5));
        let ids: std::collections::HashSet<_> = scoped.boxes().map(DiagramBox::id).collect();
        assert_eq!(ids, [0, 1, 2, 4, 5].map(BoxId::new).into());
    }

    #[test]
    fn a_group_holds_the_members_that_are_not_inside_a_triple_box() {
        let d = crate::backends::fixtures::group_diagram();
        let nesting = d.nesting();
        let id = BoxId::new;
        let held = |b| d.held_boxes(&nesting, id(b)).iter().map(|b| b.id()).collect::<Vec<_>>();
        assert_eq!(held(6), [id(0), id(1), id(5)]);
        assert_eq!(held(5), [id(2), id(3)]);
        assert_eq!(d.host(id(7)), Some(id(6)));
        let top: Vec<_> = d.top_level_boxes(&nesting).map(DiagramBox::id).collect();
        assert_eq!(top, [id(4), id(6)]);
    }

    #[test]
    fn a_group_does_not_hold_itself() {
        let mut d = Diagram::new();
        let (a, b) = (BoxId::new(0), BoxId::new(1));
        d.add_box(DiagramBox::group(a, "a", GroupParts::new([a, b])));
        d.add_box(DiagramBox::group(b, "b", GroupParts::new([a])));
        let nesting = d.nesting();
        assert_eq!((nesting.parent(a), nesting.parent(b)), (None, Some(a)));
    }

    #[test]
    fn append_gives_new_ids_to_all_the_boxes() {
        let group = crate::backends::fixtures::group_diagram();
        let mut d = group.clone();
        assert_eq!(d.append(group), 8);
        let id = BoxId::new;
        assert_eq!(d.boxes().count(), 16);
        assert_eq!(d.get_box(id(13)).unwrap().parts(), [id(10), id(11)]);
        assert_eq!(d.get_box(id(14)).unwrap().parts(), [8, 9, 10, 11, 13].map(id));
        assert_eq!(d.host(id(15)), Some(id(14)));
        let last = d.connectors().last().unwrap();
        assert_eq!((last.source(), last.target()), (id(15), id(12)));
    }
}

//! The order of the property shapes in a user interface, as [SHACL 1.2 UI] defines it.
//!
//! The functions read the shapes graph. They do not draw a user interface.
//!
//! [SHACL 1.2 UI]: https://www.w3.org/TR/shacl12-ui/

use crate::rdf::parsers::parse_order_value;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object, Term, Triple};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfsVocab, ShaclUiVocab, ShaclVocab};
use rudof_rdf::rdf_core::{NeighsRDF, RDFError};
use rust_decimal::Decimal;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

/// A member of a sequence of the user interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiItem<T> {
    /// A property shape.
    Property(T),
    /// A property group with its members, in order.
    Group { group: T, members: Vec<UiItem<T>> },
}

/// The [presentation order] of the property shapes of `node_shape`, with their property groups.
///
/// The groups can be nested with `shui:parentGroup`. A member without `sh:order` has the order of
/// `shui:defaultOrder`, or it is after the members that have one. If two members have the same order, the
/// label decides, and then the identifier. The label is `sh:name` or `rdfs:label`, or a local name. A
/// literal without a language is preferred, and the configuration of the languages is not read.
///
/// [presentation order]: https://www.w3.org/TR/shacl12-ui/#grouping-and-ordering
pub fn presentation_order<RDF: NeighsRDF>(
    graph: &RDF,
    node_shape: &RDF::Term,
) -> Result<Vec<UiItem<RDF::Term>>, RDFError> {
    let shapes = objects(graph, node_shape, ShaclVocab::sh_property())?;
    Sequences::new(graph, shapes)?.items()
}

/// The property shapes of `node_shape` with the [role] `role`, the preferred one first.
///
/// The ones with an order for the role are before the ones that only have the role.
///
/// [role]: https://www.w3.org/TR/shacl12-ui/#property-roles
pub fn role_precedence<RDF: NeighsRDF>(
    graph: &RDF,
    node_shape: &RDF::Term,
    role: &RDF::Term,
) -> Result<Vec<RDF::Term>, RDFError> {
    let annotations = annotated_orders(graph, role)?;
    let mut shapes = Vec::new();
    for shape in objects(graph, node_shape, ShaclVocab::sh_property())? {
        let mut has_role = false;
        let mut orders = Vec::new();
        for value in objects(graph, &shape, ShaclUiVocab::shui_property_role())? {
            if value == *role {
                has_role = true;
                orders.extend(annotations.get(&shape.to_string()).copied());
            } else if !value.is_literal() && objects(graph, &value, ShaclUiVocab::shui_property_role())?.contains(role)
            {
                has_role = true;
                // An annotation without an order is after the ones that have it, but before a direct role
                orders.push(order(graph, &value)?.unwrap_or(Decimal::MAX));
            }
        }
        if has_role {
            let label = label(graph, &shape, true)?;
            shapes.push((Position::new(orders.into_iter().min(), label, &shape), shape));
        }
    }
    Ok(sorted(shapes))
}

/// The property shapes for the columns of a `shui:ValueTableViewer`: the ones of the `sh:node` of
/// `property_shape`, in their presentation order.
pub fn table_columns<RDF: NeighsRDF>(graph: &RDF, property_shape: &RDF::Term) -> Result<Vec<RDF::Term>, RDFError> {
    let mut shapes = HashSet::new();
    for node_shape in objects(graph, property_shape, ShaclVocab::sh_node())? {
        shapes.extend(objects(graph, &node_shape, ShaclVocab::sh_property())?);
    }
    let mut columns = Vec::new();
    let mut pending = Sequences::new(graph, shapes)?.items()?;
    pending.reverse();
    while let Some(item) = pending.pop() {
        match item {
            UiItem::Property(shape) => columns.push(shape),
            UiItem::Group { members, .. } => pending.extend(members.into_iter().rev()),
        }
    }
    Ok(columns)
}

/// What decides the place in a sequence. The members without an order are the last ones.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    without_order: bool,
    order: Option<Decimal>,
    label: String,
    id: String,
}

impl Position {
    fn new(order: Option<Decimal>, label: String, term: &impl ToString) -> Self {
        Self {
            without_order: order.is_none(),
            order,
            label,
            id: term.to_string(),
        }
    }
}

fn sorted<T>(mut members: Vec<(Position, T)>) -> Vec<T> {
    members.sort_by(|(a, _), (b, _)| a.cmp(b));
    members.into_iter().map(|(_, member)| member).collect()
}

/// The property shapes and the groups inside each group, and at the top level.
struct Sequences<'a, RDF: NeighsRDF> {
    graph: &'a RDF,
    default_order: Option<Decimal>,
    shapes: HashMap<Option<RDF::Term>, Vec<RDF::Term>>,
    groups: HashMap<Option<RDF::Term>, Vec<RDF::Term>>,
}

impl<'a, RDF: NeighsRDF> Sequences<'a, RDF> {
    fn new(graph: &'a RDF, property_shapes: HashSet<RDF::Term>) -> Result<Self, RDFError> {
        let mut shapes: HashMap<_, Vec<_>> = HashMap::new();
        for shape in property_shapes {
            let group = first(objects(graph, &shape, ShaclVocab::sh_group())?);
            shapes.entry(group).or_default().push(shape);
        }

        let mut parents = HashMap::new();
        let mut pending: Vec<RDF::Term> = shapes.keys().flatten().cloned().collect();
        while let Some(group) = pending.pop() {
            if let Entry::Vacant(entry) = parents.entry(group) {
                let parent = first(objects(graph, entry.key(), ShaclUiVocab::shui_parent_group())?);
                pending.extend(parent.clone());
                entry.insert(parent);
            }
        }
        for group in cycles(&parents) {
            parents.insert(group, None);
        }
        let mut groups: HashMap<_, Vec<_>> = HashMap::new();
        for (group, parent) in parents {
            groups.entry(parent).or_default().push(group);
        }

        Ok(Self {
            graph,
            default_order: default_order(graph)?,
            shapes,
            groups,
        })
    }

    fn items(&self) -> Result<Vec<UiItem<RDF::Term>>, RDFError> {
        self.members(&None)
    }

    fn members(&self, group: &Option<RDF::Term>) -> Result<Vec<UiItem<RDF::Term>>, RDFError> {
        let mut members = Vec::new();
        for shape in self.shapes.get(group).into_iter().flatten() {
            members.push((self.position(shape, true)?, UiItem::Property(shape.clone())));
        }
        for group in self.groups.get(group).into_iter().flatten() {
            let item = UiItem::Group {
                group: group.clone(),
                members: crate::with_stack(|| self.members(&Some(group.clone())))?,
            };
            members.push((self.position(group, false)?, item));
        }
        Ok(sorted(members))
    }

    fn position(&self, term: &RDF::Term, is_property: bool) -> Result<Position, RDFError> {
        let order = order(self.graph, term)?.or(self.default_order);
        Ok(Position::new(order, label(self.graph, term, is_property)?, term))
    }
}

/// The groups whose chain of parents leads back to them.
fn cycles<T: Clone + Eq + std::hash::Hash>(parents: &HashMap<T, Option<T>>) -> Vec<T> {
    let mut done = HashSet::new();
    let mut cycles = Vec::new();
    for start in parents.keys() {
        let mut chain = Vec::new();
        let mut next = Some(start);
        while let Some(group) = next.filter(|group| done.insert(*group)) {
            chain.push(group);
            next = parents.get(group).and_then(Option::as_ref);
        }
        // The chain stops at a group of this chain only if there is a cycle
        if let Some(position) = next.and_then(|group| chain.iter().position(|g| *g == group)) {
            cycles.extend(chain[position..].iter().map(|group| (*group).clone()));
        }
    }
    cycles
}

fn objects<RDF: NeighsRDF>(graph: &RDF, subject: &RDF::Term, predicate: IriS) -> Result<HashSet<RDF::Term>, RDFError> {
    graph.objects_for(subject, &predicate.into())
}

/// The value of a property that must have only one. The choice is stable if there are more.
fn first<T: ToString>(values: HashSet<T>) -> Option<T> {
    values.into_iter().min_by_key(ToString::to_string)
}

fn order<RDF: NeighsRDF>(graph: &RDF, term: &RDF::Term) -> Result<Option<Decimal>, RDFError> {
    smallest_order::<RDF>(objects(graph, term, ShaclVocab::sh_order())?)
}

fn smallest_order<RDF: NeighsRDF>(values: impl IntoIterator<Item = RDF::Term>) -> Result<Option<Decimal>, RDFError> {
    let orders = values.into_iter().map(|value| {
        let literal = RDF::term_as_literal(&value)?;
        let literal: ConcreteLiteral = literal.try_into().map_err(|_| RDFError::LiteralAsSLiteral {
            literal: value.to_string(),
        })?;
        Ok(parse_order_value(literal)?.to_decimal())
    });
    Ok(orders.collect::<Result<Vec<_>, RDFError>>()?.into_iter().min())
}

fn default_order<RDF: NeighsRDF>(graph: &RDF) -> Result<Option<Decimal>, RDFError> {
    let values = with_predicate(graph, ShaclUiVocab::shui_default_order())?;
    smallest_order::<RDF>(values.into_iter().map(|(_, value)| value))
}

/// The orders in the annotations of `shape shui:propertyRole role`, by shape.
fn annotated_orders<RDF: NeighsRDF>(graph: &RDF, role: &RDF::Term) -> Result<HashMap<String, Decimal>, RDFError> {
    let role = RDF::term_as_object(role)?;
    let mut orders: HashMap<String, Decimal> = HashMap::new();
    for (reifier, triple) in with_predicate(graph, RdfVocab::rdf_reifies())? {
        let Ok(Object::Triple {
            subject,
            predicate,
            object,
        }) = RDF::term_as_object(&triple)
        else {
            continue;
        };
        if predicate != ShaclUiVocab::shui_property_role() || *object != role {
            continue;
        }
        if let Some(order) = order(graph, &reifier)? {
            let shape: RDF::Term = RDF::object_as_term(&match *subject {
                IriOrBlankNode::Iri(iri) => Object::Iri(iri),
                IriOrBlankNode::BlankNode(label) => Object::BlankNode(label),
            });
            let smallest = orders.entry(shape.to_string()).or_insert(order);
            *smallest = order.min(*smallest);
        }
    }
    Ok(orders)
}

fn with_predicate<RDF: NeighsRDF>(graph: &RDF, predicate: IriS) -> Result<Vec<(RDF::Term, RDF::Term)>, RDFError> {
    let triples = graph
        .triples_with_predicate(&predicate.into())
        .map_err(|e| RDFError::DefaultError { msg: e.to_string() })?;
    Ok(triples
        .map(|triple| {
            let (subject, _, object) = triple.into_components();
            (subject.into(), object)
        })
        .collect())
}

/// The text of a property shape or a group, to sort the members with the same order.
fn label<RDF: NeighsRDF>(graph: &RDF, term: &RDF::Term, is_property: bool) -> Result<String, RDFError> {
    let (predicate, named) = if is_property {
        (
            ShaclVocab::sh_name(),
            first(objects(graph, term, ShaclVocab::sh_path())?),
        )
    } else {
        (RdfsVocab::rdfs_label(), Some(term.clone()))
    };
    let labels = objects(graph, term, predicate)?;
    let labels = labels.iter().filter_map(|label| match RDF::term_as_object(label) {
        Ok(Object::Literal(l)) => Some((l.lang().map(|lang| lang.to_string()), l.lexical_form().to_string())),
        _ => None,
    });
    if let Some((_, label)) = labels.min() {
        return Ok(label);
    }
    Ok(match named.map(|named| RDF::term_as_object(&named)) {
        Some(Ok(Object::Iri(iri))) => {
            let iri = iri.as_str();
            iri.rsplit(['#', '/']).next().unwrap_or(iri).to_owned()
        },
        _ => String::new(),
    })
}

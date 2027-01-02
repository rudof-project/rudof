//! The scope of the blank nodes: a label names a node only inside its document.

use oxrdf::{
    BlankNode, BlankNodeRef, Graph, GraphName, GraphNameRef, NamedOrBlankNode, NamedOrBlankNodeRef, QuadRef, Term,
    TermRef, Triple, TripleRef,
};
use std::collections::{HashMap, HashSet};

/// The new nodes of the blank nodes that had to be renamed.
pub type BlankNodeRenames = HashMap<BlankNode, BlankNode>;

/// Adds the triples of `source` to `graph`, with the new nodes.
pub(super) fn add(graph: &mut Graph, source: &Graph, renames: &BlankNodeRenames) {
    for triple in source {
        if renames.is_empty() {
            graph.insert(triple);
        } else {
            graph.insert(&rename(triple.into_owned(), renames));
        }
    }
}

/// New nodes for the labels of `document` that `dataset` also has.
pub(super) fn conflicts<'a>(
    document: impl Iterator<Item = QuadRef<'a>>,
    dataset: impl Iterator<Item = QuadRef<'a>>,
) -> BlankNodeRenames {
    let mut labels = HashSet::new();
    for quad in document {
        visit_quad(quad, &mut |node| _ = labels.insert(node.as_str()));
    }
    let mut renames = HashMap::new();
    if !labels.is_empty() {
        for quad in dataset {
            visit_quad(quad, &mut |node| {
                if labels.remove(node.as_str()) {
                    renames.insert(node.into_owned(), BlankNode::default());
                }
            });
        }
    }
    renames
}

fn visit_quad<'a>(quad: QuadRef<'a>, f: &mut impl FnMut(BlankNodeRef<'a>)) {
    if let GraphNameRef::BlankNode(node) = quad.graph_name {
        f(node);
    }
    visit(quad.into(), f);
}

/// Calls `f` with the blank nodes of `triple`, also the ones in triple terms.
fn visit<'a>(triple: TripleRef<'a>, f: &mut impl FnMut(BlankNodeRef<'a>)) {
    if let NamedOrBlankNodeRef::BlankNode(node) = triple.subject {
        f(node);
    }
    match triple.object {
        TermRef::BlankNode(node) => f(node),
        TermRef::Triple(triple) => visit(triple.as_ref(), f),
        _ => {},
    }
}

pub(super) fn rename_graph_name(name: GraphName, renames: &BlankNodeRenames) -> GraphName {
    match name {
        GraphName::BlankNode(node) => renames.get(&node).cloned().unwrap_or(node).into(),
        other => other,
    }
}

fn rename(triple: Triple, renames: &BlankNodeRenames) -> Triple {
    let new = |node: BlankNode| renames.get(&node).cloned().unwrap_or(node);
    let subject = match triple.subject {
        NamedOrBlankNode::BlankNode(node) => NamedOrBlankNode::BlankNode(new(node)),
        iri => iri,
    };
    let object = match triple.object {
        Term::BlankNode(node) => Term::BlankNode(new(node)),
        Term::Triple(triple) => Term::Triple(Box::new(rename(*triple, renames))),
        other => other,
    };
    Triple::new(subject, triple.predicate, object)
}

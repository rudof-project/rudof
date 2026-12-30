//! The scope of the blank nodes: a label names a node only inside its document.

use oxrdf::{BlankNode, BlankNodeRef, Graph, NamedOrBlankNode, NamedOrBlankNodeRef, Term, TermRef, Triple, TripleRef};
use std::collections::{HashMap, HashSet};

/// The new nodes of the blank nodes that had to be renamed.
pub type BlankNodeRenames = HashMap<BlankNode, BlankNode>;

/// Adds the triples of `document` to `graph`. The labels that are already in `graph` are other nodes, so
/// they get a new label. With `known`, the document was read before, and it has the same nodes again.
pub(super) fn merge(graph: &mut Graph, document: &Graph, known: Option<BlankNodeRenames>) -> BlankNodeRenames {
    let renames = known.unwrap_or_else(|| conflicts(document, graph));
    for triple in document {
        if renames.is_empty() {
            graph.insert(triple);
        } else {
            graph.insert(&rename(triple.into_owned(), &renames));
        }
    }
    renames
}

/// New nodes for the labels of `document` that `graph` also has.
pub(super) fn conflicts(document: &Graph, graph: &Graph) -> BlankNodeRenames {
    let mut labels = HashSet::new();
    for triple in document {
        visit(triple, &mut |node| _ = labels.insert(node.as_str()));
    }
    let mut renames = HashMap::new();
    if !labels.is_empty() {
        for triple in graph {
            visit(triple, &mut |node| {
                if labels.remove(node.as_str()) {
                    renames.insert(node.into_owned(), BlankNode::default());
                }
            });
        }
    }
    renames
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

/// A copy of `graph` with the new nodes.
pub(super) fn rename_all(graph: &Graph, renames: &BlankNodeRenames) -> Graph {
    graph
        .iter()
        .map(|triple| rename(triple.into_owned(), renames))
        .collect()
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

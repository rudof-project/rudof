//! The triple terms that the graph reifies: `reifier rdf:reifies <<( s p o )>>`.

use rudof_iri::IriS;
use rudof_rdf::rdf_core::{
    NeighsRDF,
    term::{IriOrBlankNode, Object, Triple as _},
};
use shex_ast::{Node, Pred};
use std::collections::HashMap;

const RDF_REIFIES: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies";

/// The reifiers of a graph, and the triples that it reifies but does not contain (the
/// *non-asserted* ones), as arcs of their subject and of their object.
#[derive(Debug, Default)]
pub(crate) struct ReifiedTriples {
    reifiers: HashMap<Node, Vec<Node>>,
    non_asserted: HashMap<Node, Vec<(Pred, Node)>>,
}

impl ReifiedTriples {
    /// Reads all the `rdf:reifies` triples of `rdf`.
    pub(crate) fn read<S: NeighsRDF>(rdf: &S) -> Result<Self, String> {
        let mut result = ReifiedTriples::default();
        let mut terms = Vec::new();
        for triple in rdf
            .triples_with_predicate(&rdf_reifies().into())
            .map_err(|e| e.to_string())?
        {
            let term = to_node::<S>(triple.obj().clone())?;
            if !matches!(term.as_object(), Object::Triple { .. }) {
                continue;
            }
            let reifier = to_node::<S>(triple.subj().clone().into())?;
            let reifiers = result.reifiers.entry(term.clone()).or_default();
            if reifiers.is_empty() {
                terms.push(term);
            }
            reifiers.push(reifier);
        }
        for term in terms {
            if is_asserted(&term, rdf)? {
                continue;
            }
            let Object::Triple {
                subject,
                predicate,
                object,
            } = term.as_object()
            else {
                continue;
            };
            let subject = subject_node(subject);
            let object = Node::from((**object).clone());
            for (node, is_direct, value) in [(&subject, true, &object), (&object, false, &subject)] {
                let arc = (Pred::non_asserted(predicate.clone(), is_direct), value.clone());
                result.non_asserted.entry(node.clone()).or_default().push(arc);
            }
        }
        // The order of the triples in the graph can change between runs
        result
            .reifiers
            .values_mut()
            .for_each(|reifiers| reifiers.sort_unstable());
        result
            .non_asserted
            .values_mut()
            .for_each(|arcs| arcs.sort_by(|(p, v), (q, w)| (p.iri(), v).cmp(&(q.iri(), w))));
        Ok(result)
    }

    pub(crate) fn reifiers(&self, term: &Node) -> &[Node] {
        self.reifiers.get(term).map_or(&[], Vec::as_slice)
    }

    /// The non-asserted triples with the subject or the object `node`, as arcs of `node`.
    pub(crate) fn non_asserted(&self, node: &Node) -> &[(Pred, Node)] {
        self.non_asserted.get(node).map_or(&[], Vec::as_slice)
    }
}

pub(crate) fn rdf_reifies() -> IriS {
    IriS::new_unchecked(RDF_REIFIES)
}

/// The triple term of the arc `(pred, value)` of `node`. There is none if its subject is a literal
/// or a triple term.
pub(crate) fn triple_term(node: &Node, pred: &Pred, value: &Node) -> Option<Node> {
    let (subject, object) = if pred.is_direct() { (node, value) } else { (value, node) };
    let subject = match subject.as_object() {
        Object::Iri(iri) => IriOrBlankNode::Iri(iri.clone()),
        Object::BlankNode(id) => IriOrBlankNode::BlankNode(id.clone()),
        Object::Literal(_) | Object::Triple { .. } => return None,
    };
    Some(Node::from(Object::Triple {
        subject: Box::new(subject),
        predicate: pred.iri().clone(),
        object: Box::new(object.as_object().clone()),
    }))
}

pub(crate) fn subject_node(subject: &IriOrBlankNode) -> Node {
    Node::from(match subject {
        IriOrBlankNode::Iri(iri) => Object::Iri(iri.clone()),
        IriOrBlankNode::BlankNode(id) => Object::BlankNode(id.clone()),
    })
}

/// Whether the triple of the triple term `term` is in the graph.
pub(crate) fn is_asserted<S: NeighsRDF>(term: &Node, rdf: &S) -> Result<bool, String> {
    let Object::Triple {
        subject,
        predicate,
        object,
    } = term.as_object()
    else {
        return Ok(false);
    };
    let subject: S::Term = subject_node(subject).as_object().clone().into();
    let subject = S::term_as_subject(&subject).map_err(|e| e.to_string())?;
    let predicate: S::IRI = predicate.clone().into();
    let object: S::Term = (**object).clone().into();
    rdf.contains(&subject, &predicate, &object).map_err(|e| e.to_string())
}

fn to_node<S: NeighsRDF>(term: S::Term) -> Result<Node, String> {
    let shown = term.to_string();
    let object: Object = term
        .try_into()
        .map_err(|_| format!("term {shown} is not an RDF node"))?;
    Ok(Node::from(object))
}

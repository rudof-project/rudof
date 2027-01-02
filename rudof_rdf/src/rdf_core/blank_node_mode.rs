use std::collections::HashMap;
use std::fmt::Display;
use std::str::FromStr;

use oxrdf::{BlankNode, GraphName, NamedOrBlankNode, Quad, Term, Triple};

use crate::rdf_core::RDFError;

/// Controls how blank node identifiers are written out during RDF serialization.
///
/// Turtle parsers (and other RDF parsers) commonly assign long, random-looking
/// identifiers to anonymous blank nodes (e.g. those written as `[...]` or `()`
/// in Turtle). Those identifiers are not meaningful to a reader and make
/// serialized output noisy. [`BlankNodeMode::Simplify`] rewrites them to short
/// sequential identifiers (`_:b0`, `_:b1`, ...) assigned in the order they are
/// first encountered while serializing.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum BlankNodeMode {
    /// Rewrite blank node identifiers to short sequential ids (`_:b0`, `_:b1`, ...).
    #[default]
    Simplify,

    /// Keep the blank node identifiers exactly as they are stored in the graph.
    Preserve,
}

impl FromStr for BlankNodeMode {
    type Err = RDFError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "simplify" => Ok(BlankNodeMode::Simplify),
            "preserve" => Ok(BlankNodeMode::Preserve),
            _ => Err(RDFError::NotSupportedRDFFormatError {
                format: format!("Unknown blank node mode: {s}. Expected 'simplify' or 'preserve'"),
            }),
        }
    }
}

impl Display for BlankNodeMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlankNodeMode::Simplify => write!(f, "simplify"),
            BlankNodeMode::Preserve => write!(f, "preserve"),
        }
    }
}

/// Applies `mode` to `triples`, relabeling blank nodes when `mode` is
/// [`BlankNodeMode::Simplify`] and returning `triples` unchanged otherwise.
///
/// Blank nodes are renamed to `b0`, `b1`, ... in the order they are first
/// encountered while scanning `triples` in order, so the same source blank
/// node always maps to the same short identifier within one call.
pub fn apply_blank_node_mode(triples: Vec<Triple>, mode: BlankNodeMode) -> Vec<Triple> {
    if mode == BlankNodeMode::Preserve {
        return triples;
    }

    let mut labels = ShortLabels::default();
    triples.into_iter().map(|t| labels.triple(t)).collect()
}

/// As [`apply_blank_node_mode`], for the quads of a dataset. A blank node has the same label in all the graphs.
pub fn apply_blank_node_mode_to_quads(quads: Vec<Quad>, mode: BlankNodeMode) -> Vec<Quad> {
    if mode == BlankNodeMode::Preserve {
        return quads;
    }
    let mut labels = ShortLabels::default();
    quads.into_iter().map(|q| labels.quad(q)).collect()
}

/// The short label of each blank node.
#[derive(Default)]
struct ShortLabels(HashMap<BlankNode, BlankNode>);

impl ShortLabels {
    fn node(&mut self, node: BlankNode) -> BlankNode {
        let next_id = self.0.len();
        self.0
            .entry(node)
            .or_insert_with(|| BlankNode::new_unchecked(format!("b{next_id}")))
            .clone()
    }

    fn quad(&mut self, quad: Quad) -> Quad {
        let graph_name = match quad.graph_name {
            GraphName::BlankNode(b) => self.node(b).into(),
            other => other,
        };
        self.triple(Triple::new(quad.subject, quad.predicate, quad.object))
            .in_graph(graph_name)
    }

    fn triple(&mut self, triple: Triple) -> Triple {
        let subject = match triple.subject {
            NamedOrBlankNode::BlankNode(b) => self.node(b).into(),
            other => other,
        };
        let object = match triple.object {
            Term::BlankNode(b) => self.node(b).into(),
            Term::Triple(t) => self.triple(*t).into(),
            other => other,
        };
        Triple::new(subject, triple.predicate, object)
    }
}

#[cfg(test)]
mod tests {
    use crate::rdf_core::{BuildRDF, RDFFormat};
    use crate::rdf_impl::{OxigraphInMemory, ReaderMode};

    #[test]
    fn a_node_has_the_same_label_inside_triple_terms() {
        let read = |data: &str| OxigraphInMemory::from_str(data, &RDFFormat::NTriples, None, &ReaderMode::Strict);
        let graph = read(
            "_:x <http://example.org/p> _:y .\n\
             _:r <http://example.org/says> <<( _:x <http://example.org/p> <<( _:y <http://example.org/p> _:z )>> )>> .",
        )
        .unwrap();
        let mut out = Vec::new();
        graph.serialize(&RDFFormat::NTriples, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(read(&text).unwrap().is_isomorphic(&graph), "{text}");
    }
}

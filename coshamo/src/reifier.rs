//! The constraints on triples of RDF 1.2: triple terms and reifiers.

use crate::{Cardinality, NodeKind, NonAsserted, Path, Property, Shape, TripleExpr, ValueConstraint};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::vocabs::RdfVocab;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// A constraint on the parts of a triple term, as `<<( S P O )>>` in ShEx.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(default)]
pub struct TripleTerm {
    #[serde(skip_serializing_if = "ValueConstraint::is_any")]
    pub subject: ValueConstraint,
    /// Usually a set with one IRI.
    #[serde(skip_serializing_if = "ValueConstraint::is_any")]
    pub predicate: ValueConstraint,
    #[serde(skip_serializing_if = "ValueConstraint::is_any")]
    pub object: ValueConstraint,
    /// `true` if the graph must have the triple, and `false` if it must not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asserted: Option<bool>,
}

impl TripleTerm {
    /// The constraints on the subject, the predicate and the object.
    pub fn parts(&self) -> [&ValueConstraint; 3] {
        [&self.subject, &self.predicate, &self.object]
    }
}

/// In its simplest form: without constraints on the parts, it is a [`NodeKind`].
impl From<TripleTerm> for ValueConstraint {
    fn from(triple_term: TripleTerm) -> Self {
        if triple_term == TripleTerm::default() {
            ValueConstraint::NodeKind(NodeKind::TripleTerm)
        } else {
            ValueConstraint::TripleTerm(Box::new(triple_term))
        }
    }
}

impl Display for TripleTerm {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.asserted {
            Some(true) => write!(f, "ASSERTED ")?,
            Some(false) => write!(f, "NONASSERTED ")?,
            None => {},
        }
        write!(f, "<<( {} {} {} )>>", self.subject, self.predicate, self.object)
    }
}

/// Some reifiers of a triple, as a block `{| R |}` of ShEx.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReifierBlock {
    /// What each reifier of the block must satisfy.
    pub reifier: ValueConstraint,
    /// The number of reifiers in the block.
    pub cardinality: Cardinality,
}

/// The path from a triple term to its reifiers.
fn reifiers_path() -> Path {
    Path::Inverse(IriS::new_unchecked(RdfVocab::RDF_REIFIES))
}

/// The reifiers of a triple are the values of `^rdf:reifies` for its triple term. Thus,
/// `:p IRI {| R |}` says that the triple term of each `:p` triple conforms to `{ ^rdf:reifies R }`,
/// and the reifiers have the same operators as the other values.
impl Property {
    /// Adds a constraint: each reifier of a triple is in one of the blocks. It has no effect
    /// without blocks.
    #[must_use]
    pub fn with_reifiers(self, blocks: impl IntoIterator<Item = ReifierBlock>) -> Self {
        let blocks = blocks.into_iter().map(|block| {
            let property = Property::new(block.reifier, block.cardinality);
            TripleExpr::Property(reifiers_path(), property)
        });
        let mut shape = Shape::new();
        shape.add_triple_expr(TripleExpr::each_of(blocks, Cardinality::ONE));
        let triple = ValueConstraint::and([self.triple().clone(), shape.into()]);
        self.with_triple(triple)
    }

    /// The constraint on the triple term of each triple, which includes the one on the value. The
    /// value of an inverse path is the subject.
    pub(crate) fn triple_term(&self, path: &Path) -> ValueConstraint {
        if self.value().is_any() {
            return self.triple().clone();
        }
        let is_subject = matches!(path, Path::Inverse(_) | Path::NonAsserted(NonAsserted::Inverse(_)));
        let mut triple_term = TripleTerm::default();
        *(if is_subject {
            &mut triple_term.subject
        } else {
            &mut triple_term.object
        }) = self.value().clone();
        ValueConstraint::and([triple_term.into(), self.triple().clone()])
    }

    /// The blocks that represent [`Self::triple`]. It is empty if there is no constraint, and
    /// `None` if the blocks of one property are not enough.
    pub fn reifiers(&self) -> Option<Vec<ReifierBlock>> {
        let mut groups = self.reifier_groups()?;
        match groups.len() {
            0 => Some(Vec::new()),
            1 => groups.pop(),
            _ => None,
        }
    }

    /// Like [`Self::reifiers`], but a triple must satisfy each of the lists of blocks.
    pub(crate) fn reifier_groups(&self) -> Option<Vec<Vec<ReifierBlock>>> {
        let shape = match self.triple() {
            ValueConstraint::Any => return Some(Vec::new()),
            ValueConstraint::Shape(shape) => shape,
            _ => return None,
        };
        if shape.is_closed_for_some_triples() || !shape.extends().is_empty() || !shape.constraint().is_any() {
            return None;
        }
        let to_block = |member: TripleExpr| match member {
            TripleExpr::Property(path, property)
                if path == reifiers_path()
                    && property.set_constraints().is_empty()
                    && property.triple().is_any()
                    && property.annotations().is_empty() =>
            {
                Some(ReifierBlock {
                    cardinality: property.cardinality(),
                    reifier: property.value().clone(),
                })
            },
            _ => None,
        };
        let groups = shape.members().into_iter().map(|member| match member {
            TripleExpr::EachOf(members, Cardinality::ONE) => members.into_iter().map(to_block).collect(),
            member => to_block(member).map(|block| vec![block]),
        });
        groups.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: NodeKind, cardinality: &str) -> ReifierBlock {
        ReifierBlock {
            reifier: ValueConstraint::NodeKind(kind),
            cardinality: cardinality.parse().unwrap(),
        }
    }

    #[test]
    fn blocks_are_a_constraint_on_the_triple_term() {
        let property = Property::default();
        assert_eq!(property.reifiers(), Some(Vec::new()));
        assert_eq!(property.clone().with_reifiers([]), property);

        let iri = block(NodeKind::Iri, "1");
        let bnode = block(NodeKind::BNode, "0..*");
        let property = property.with_reifiers([iri.clone(), bnode.clone()]);
        assert_eq!(property.reifiers(), Some(vec![iri.clone(), bnode]));
        // Two equal blocks are one
        let twice = Property::default().with_reifiers([iri.clone(), iri]);
        assert_eq!(twice.reifiers(), Some(vec![block(NodeKind::Iri, "2")]));
    }

    #[test]
    fn the_conjunction_of_two_blocks_is_about_the_same_reifiers() {
        let some = Property::default().with_reifiers([block(NodeKind::Iri, "1..*")]);
        let one = Property::default().with_reifiers([block(NodeKind::NonLiteral, "0..1")]);
        let both = some.clone().and(one).reifiers().unwrap();
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].cardinality, Cardinality::ONE);
        assert_eq!(both[0].reifier.conjuncts().len(), 2);

        // A reifier is in a block of each of the lists
        let lists = Property::default().with_reifiers([block(NodeKind::Iri, "1"), block(NodeKind::BNode, "1")]);
        let both = some.and(lists);
        assert_eq!(both.reifiers(), None);
        assert_eq!(both.reifier_groups().unwrap().len(), 2);
    }

    #[test]
    fn a_triple_term_without_constraints_is_a_node_kind() {
        let any = ValueConstraint::from(TripleTerm::default());
        assert_eq!(any, ValueConstraint::NodeKind(NodeKind::TripleTerm));
        let asserted = ValueConstraint::from(TripleTerm {
            asserted: Some(true),
            ..TripleTerm::default()
        });
        assert_eq!(asserted.to_string(), "ASSERTED <<( _ _ _ )>>");
    }
}

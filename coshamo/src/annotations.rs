use crate::{Literal, Value};
use indexmap::{IndexMap, IndexSet};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::vocabs::RdfsVocab;
use serde::{Deserialize, Serialize};

/// What a shape or a property says about itself, for example its `rdfs:label`. It does not change
/// which nodes conform to a shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Annotations(IndexMap<IriS, IndexSet<Value>>);

impl Annotations {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, predicate: IriS, value: Value) {
        self.0.entry(predicate).or_default().insert(value);
    }

    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.add(RdfsVocab::rdfs_label(), Value::Literal(Literal::string(label)));
        self
    }

    #[must_use]
    pub fn with_comment(mut self, comment: impl Into<String>) -> Self {
        self.add(RdfsVocab::rdfs_comment(), Value::Literal(Literal::string(comment)));
        self
    }

    /// The text of `rdfs:label`. If there are several, it prefers the one without a language.
    pub fn label(&self) -> Option<&str> {
        self.text(&RdfsVocab::rdfs_label())
    }

    /// The text of `rdfs:comment`. If there are several, it prefers the one without a language.
    pub fn comment(&self) -> Option<&str> {
        self.text(&RdfsVocab::rdfs_comment())
    }

    /// The text of the annotations with a predicate. If there are several, it prefers the one without
    /// a language.
    pub fn text(&self, predicate: &IriS) -> Option<&str> {
        let literals = self.values(predicate).filter_map(|value| match value {
            Value::Literal(literal) => Some(literal),
            Value::Iri(_) | Value::TripleTerm(_) => None,
        });
        // The first one of the minimum
        literals
            .min_by_key(|literal| literal.lang().is_some())
            .map(Literal::lexical_form)
    }

    pub fn values(&self, predicate: &IriS) -> impl Iterator<Item = &Value> {
        self.0.get(predicate).into_iter().flatten()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&IriS, &Value)> {
        self.0.iter().flat_map(|(p, values)| values.iter().map(move |v| (p, v)))
    }

    pub fn predicates(&self) -> impl Iterator<Item = &IriS> {
        self.0.keys()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn extend(&mut self, other: Annotations) {
        for (predicate, values) in other.0 {
            self.0.entry(predicate).or_default().extend(values);
        }
    }
}

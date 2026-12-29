use super::shape_expr::{ShapeExpr, ShapeExprWrapper};
use crate::{Annotation, NodeConstraint, ObjectValue, SemAct, ValueSetValue};
use prefixmap::error::DerefError;
use prefixmap::{DerefIri, IriRef, PrefixMap};
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};

/// `<<( S P O )>>`: a constraint on a triple term.
///
/// A part that is `None` accepts any term, as `.` in ShExC.
#[derive(Deserialize, Serialize, Debug, Default, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct TripleTermConstraint {
    /// `true` if the triple must be in the graph, and `false` if it must not
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asserted: Option<bool>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<Box<ShapeExprWrapper>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predicate: Option<TripleTermPredicate>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<Box<ShapeExprWrapper>>,

    #[serde(default, rename = "semActs", skip_serializing_if = "Option::is_none")]
    pub sem_acts: Option<Vec<SemAct>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Vec<Annotation>>,
}

impl TripleTermConstraint {
    pub fn new(
        subject: Option<ShapeExpr>,
        predicate: Option<TripleTermPredicate>,
        object: Option<ShapeExpr>,
    ) -> TripleTermConstraint {
        TripleTermConstraint {
            asserted: None,
            subject: subject.map(|se| Box::new(se.into())),
            predicate,
            object: object.map(|se| Box::new(se.into())),
            sem_acts: None,
            annotations: None,
        }
    }

    #[must_use]
    pub fn with_asserted(mut self, asserted: Option<bool>) -> Self {
        self.asserted = asserted;
        self
    }

    #[must_use]
    pub fn with_sem_acts(mut self, sem_acts: Option<Vec<SemAct>>) -> Self {
        self.sem_acts = sem_acts;
        self
    }

    #[must_use]
    pub fn with_annotations(mut self, annotations: Option<Vec<Annotation>>) -> Self {
        self.annotations = annotations;
        self
    }

    /// Checks that a value set in the predicate has only IRIs and ranges of IRIs.
    pub fn has_valid_predicate(&self) -> bool {
        let Some(TripleTermPredicate::Values(nc)) = &self.predicate else {
            return true;
        };
        let only_values =
            nc.node_kind().is_none() && nc.datatype().is_none() && nc.xs_facet().unwrap_or_default().is_empty();
        only_values
            && nc.values().is_some_and(|values| {
                values.iter().all(|value| {
                    matches!(
                        value,
                        ValueSetValue::ObjectValue(ObjectValue::IriRef(_))
                            | ValueSetValue::IriStem { .. }
                            | ValueSetValue::IriStemRange { .. }
                    )
                })
            })
    }

    pub fn subject(&self) -> Option<&ShapeExpr> {
        self.subject.as_ref().map(|w| &w.se)
    }

    pub fn object(&self) -> Option<&ShapeExpr> {
        self.object.as_ref().map(|w| &w.se)
    }
}

impl DerefIri for TripleTermConstraint {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        Ok(TripleTermConstraint {
            asserted: self.asserted,
            subject: self.subject.deref_iri(base, prefixmap)?,
            predicate: self.predicate.deref_iri(base, prefixmap)?,
            object: self.object.deref_iri(base, prefixmap)?,
            sem_acts: self.sem_acts.deref_iri(base, prefixmap)?,
            annotations: self.annotations.deref_iri(base, prefixmap)?,
        })
    }
}

/// The predicate of a [`TripleTermConstraint`]: an IRI, or a value set of IRIs and ranges of IRIs
#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
#[serde(try_from = "Repr", into = "Repr")]
pub enum TripleTermPredicate {
    IriRef(IriRef),
    Values(NodeConstraint),
}

impl DerefIri for TripleTermPredicate {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        Ok(match self {
            TripleTermPredicate::IriRef(iri) => TripleTermPredicate::IriRef(iri.deref_iri(base, prefixmap)?),
            TripleTermPredicate::Values(nc) => TripleTermPredicate::Values(nc.deref_iri(base, prefixmap)?),
        })
    }
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(untagged)]
enum Repr {
    IriRef(IriRef),
    ShapeExpr(Box<ShapeExpr>),
}

impl TryFrom<Repr> for TripleTermPredicate {
    type Error = &'static str;

    fn try_from(repr: Repr) -> Result<Self, Self::Error> {
        match repr {
            Repr::IriRef(iri) => Ok(TripleTermPredicate::IriRef(iri)),
            Repr::ShapeExpr(se) => match *se {
                ShapeExpr::NodeConstraint(nc) => Ok(TripleTermPredicate::Values(nc)),
                _ => Err("the predicate of a TripleTermConstraint must be an IRI or a NodeConstraint"),
            },
        }
    }
}

impl From<TripleTermPredicate> for Repr {
    fn from(predicate: TripleTermPredicate) -> Self {
        match predicate {
            TripleTermPredicate::IriRef(iri) => Repr::IriRef(iri),
            TripleTermPredicate::Values(nc) => Repr::ShapeExpr(Box::new(ShapeExpr::NodeConstraint(nc))),
        }
    }
}

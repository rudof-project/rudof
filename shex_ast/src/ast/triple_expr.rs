use std::str::FromStr;

use prefixmap::error::DerefError;
use prefixmap::{DerefIri, IriRef, PrefixMap};
use rudof_iri::IriS;
use rudof_iri::error::IriSError;
use serde::{Deserialize, Serialize, Serializer};

use crate::ast::serde_string_or_struct::*;

use super::{
    annotation::Annotation, reifier_constraint::ReifierConstraint, sem_act::SemAct, shape_expr::ShapeExpr,
    triple_expr_label::TripleExprLabel,
};

#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum TripleExpr {
    EachOf {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<TripleExprLabel>,

        expressions: Vec<TripleExprWrapper>,

        #[serde(skip_serializing_if = "Option::is_none")]
        min: Option<i32>,

        #[serde(skip_serializing_if = "Option::is_none")]
        max: Option<i32>,

        #[serde(default, rename = "semActs", skip_serializing_if = "Option::is_none")]
        sem_acts: Option<Vec<SemAct>>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        annotations: Option<Vec<Annotation>>,
    },

    OneOf {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<TripleExprLabel>,

        expressions: Vec<TripleExprWrapper>,

        #[serde(skip_serializing_if = "Option::is_none")]
        min: Option<i32>,

        #[serde(skip_serializing_if = "Option::is_none")]
        max: Option<i32>,

        #[serde(default, rename = "semActs", skip_serializing_if = "Option::is_none")]
        sem_acts: Option<Vec<SemAct>>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        annotations: Option<Vec<Annotation>>,
    },
    TripleConstraint {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<TripleExprLabel>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        negated: Option<bool>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        inverse: Option<bool>,

        /// `true` for the triples that are not in the graph, but that have a reifier
        #[serde(default, rename = "nonAsserted", skip_serializing_if = "Option::is_none")]
        non_asserted: Option<bool>,

        /// `None` is the wildcard `NONASSERTED .`, which is only for the triples that are not asserted
        #[serde(default, skip_serializing_if = "Option::is_none")]
        predicate: Option<IriRef>,

        #[serde(
            default,
            rename = "valueExpr",
            skip_serializing_if = "Option::is_none",
            serialize_with = "serialize_opt_box_string_or_struct",
            deserialize_with = "deserialize_opt_box_string_or_struct"
        )]
        value_expr: Option<Box<ShapeExpr>>,

        #[serde(skip_serializing_if = "Option::is_none")]
        min: Option<i32>,

        #[serde(skip_serializing_if = "Option::is_none")]
        max: Option<i32>,

        /// The constraints on the reifiers of each triple
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reifiers: Option<Vec<ReifierConstraint>>,

        #[serde(default, rename = "semActs", skip_serializing_if = "Option::is_none")]
        sem_acts: Option<Vec<SemAct>>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        annotations: Option<Vec<Annotation>>,
    },

    Ref(TripleExprLabel),
}

impl TripleExpr {
    pub fn triple_constraint(
        negated: Option<bool>,
        inverse: Option<bool>,
        predicate: IriRef,
        se: Option<ShapeExpr>,
        min: Option<i32>,
        max: Option<i32>,
    ) -> TripleExpr {
        TripleExpr::TripleConstraint {
            id: None,
            negated,
            inverse,
            non_asserted: None,
            predicate: Some(predicate),
            value_expr: se.map(Box::new),
            min,
            max,
            reifiers: None,
            sem_acts: None,
            annotations: None,
        }
    }

    pub fn each_of(tes: Vec<TripleExpr>) -> TripleExpr {
        let mut tews = Vec::new();
        for te in tes {
            tews.push(te.into())
        }
        TripleExpr::EachOf {
            id: None,
            expressions: tews,
            min: None,
            max: None,
            sem_acts: None,
            annotations: None,
        }
    }

    pub fn one_of(tes: Vec<TripleExpr>) -> TripleExpr {
        let mut tews = Vec::new();
        for te in tes {
            tews.push(te.into())
        }
        TripleExpr::OneOf {
            id: None,
            expressions: tews,
            min: None,
            max: None,
            sem_acts: None,
            annotations: None,
        }
    }

    /// True if the expression has an explicit cardinality.
    pub(crate) fn has_cardinality(&self) -> bool {
        match self {
            TripleExpr::EachOf { min, max, .. }
            | TripleExpr::OneOf { min, max, .. }
            | TripleExpr::TripleConstraint { min, max, .. } => min.is_some() || max.is_some(),
            TripleExpr::Ref(_) => false,
        }
    }

    #[must_use]
    pub fn with_id(mut self, new_id: Option<TripleExprLabel>) -> Self {
        match &mut self {
            TripleExpr::EachOf { id, .. } | TripleExpr::OneOf { id, .. } | TripleExpr::TripleConstraint { id, .. } => {
                *id = new_id
            },
            TripleExpr::Ref(lbl) => panic!("Can't update id to TripleExprRef({lbl:?}"),
        }
        self
    }

    #[must_use]
    pub fn with_min(mut self, new_min: Option<i32>) -> Self {
        match &mut self {
            TripleExpr::EachOf { min, .. }
            | TripleExpr::OneOf { min, .. }
            | TripleExpr::TripleConstraint { min, .. } => *min = new_min,
            TripleExpr::Ref(lbl) => panic!("Can't update min to TripleExprRef({lbl:?}"),
        }
        self
    }

    #[must_use]
    pub fn with_max(mut self, new_max: Option<i32>) -> Self {
        match &mut self {
            TripleExpr::EachOf { max, .. }
            | TripleExpr::OneOf { max, .. }
            | TripleExpr::TripleConstraint { max, .. } => *max = new_max,
            TripleExpr::Ref(lbl) => panic!("Can't update max to TripleExprRef({lbl:?}"),
        }
        self
    }

    #[must_use]
    pub fn with_sem_acts(mut self, new_sem_acts: Option<Vec<SemAct>>) -> Self {
        match &mut self {
            TripleExpr::EachOf { sem_acts, .. }
            | TripleExpr::OneOf { sem_acts, .. }
            | TripleExpr::TripleConstraint { sem_acts, .. } => *sem_acts = new_sem_acts,
            TripleExpr::Ref(lbl) => panic!("Can't update sem_acts to TripleExprRef({lbl:?}"),
        }
        self
    }

    #[must_use]
    pub fn with_annotations(mut self, new_annotations: Option<Vec<Annotation>>) -> Self {
        match &mut self {
            TripleExpr::EachOf { annotations, .. }
            | TripleExpr::OneOf { annotations, .. }
            | TripleExpr::TripleConstraint { annotations, .. } => *annotations = new_annotations,
            TripleExpr::Ref(lbl) => panic!("Can't update annotations to TripleExprRef({lbl:?}"),
        }
        self
    }

    /// Makes a triple constraint about the triples that are not asserted.
    /// It does not change the other triple expressions.
    #[must_use]
    pub fn with_non_asserted(mut self, new_non_asserted: Option<bool>) -> Self {
        if let TripleExpr::TripleConstraint { non_asserted, .. } = &mut self {
            *non_asserted = new_non_asserted;
        }
        self
    }

    /// Adds the constraints on the reifiers to a triple constraint.
    /// It does not change the other triple expressions.
    #[must_use]
    pub fn with_reifiers(mut self, new_reifiers: Option<Vec<ReifierConstraint>>) -> Self {
        if let TripleExpr::TripleConstraint { reifiers, .. } = &mut self {
            *reifiers = new_reifiers;
        }
        self
    }

    /// `NONASSERTED .`: a triple constraint about the triples that are not asserted, with any predicate
    pub fn non_asserted_wildcard(se: Option<ShapeExpr>, min: Option<i32>, max: Option<i32>) -> TripleExpr {
        TripleExpr::TripleConstraint {
            id: None,
            negated: None,
            inverse: None,
            non_asserted: Some(true),
            predicate: None,
            value_expr: se.map(Box::new),
            min,
            max,
            reifiers: None,
            sem_acts: None,
            annotations: None,
        }
    }

    pub fn add_annotation(&mut self, annotation: Annotation) {
        match self {
            Self::EachOf { annotations, .. }
            | Self::TripleConstraint { annotations, .. }
            | Self::OneOf { annotations, .. } => {
                if let Some(anns) = annotations {
                    anns.push(annotation)
                } else {
                    *annotations = Some(vec![annotation])
                }
            },
            _ => todo!(),
        }
    }
}

impl DerefIri for TripleExpr {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        match self {
            TripleExpr::EachOf {
                id,
                expressions,
                min,
                max,
                sem_acts,
                annotations,
            } => {
                let id = id.deref_iri(base, prefixmap)?;
                let annotations = annotations.deref_iri(base, prefixmap)?;
                let sem_acts = sem_acts.deref_iri(base, prefixmap)?;
                let expressions = expressions.deref_iri(base, prefixmap)?;
                Ok(TripleExpr::EachOf {
                    id,
                    expressions,
                    min,
                    max,
                    sem_acts,
                    annotations,
                })
            },
            TripleExpr::OneOf {
                id,
                expressions,
                min,
                max,
                sem_acts,
                annotations,
            } => {
                let id = id.deref_iri(base, prefixmap)?;
                let annotations = annotations.deref_iri(base, prefixmap)?;
                let sem_acts = sem_acts.deref_iri(base, prefixmap)?;
                let expressions = expressions.deref_iri(base, prefixmap)?;
                Ok(TripleExpr::OneOf {
                    id,
                    expressions,
                    min,
                    max,
                    sem_acts,
                    annotations,
                })
            },
            TripleExpr::TripleConstraint {
                id,
                negated,
                inverse,
                non_asserted,
                predicate,
                value_expr,
                min,
                max,
                reifiers,
                sem_acts,
                annotations,
            } => {
                let id = id.deref_iri(base, prefixmap)?;
                let annotations = annotations.deref_iri(base, prefixmap)?;
                let sem_acts = sem_acts.deref_iri(base, prefixmap)?;
                let predicate = predicate.deref_iri(base, prefixmap)?;
                let value_expr = value_expr.deref_iri(base, prefixmap)?;
                let reifiers = reifiers.deref_iri(base, prefixmap)?;
                Ok(TripleExpr::TripleConstraint {
                    id,
                    negated,
                    inverse,
                    non_asserted,
                    predicate,
                    value_expr,
                    min,
                    max,
                    reifiers,
                    sem_acts,
                    annotations,
                })
            },
            TripleExpr::Ref(label) => {
                let label = label.deref_iri(base, prefixmap)?;
                Ok(TripleExpr::Ref(label))
            },
        }
    }
}

impl FromStr for TripleExpr {
    type Err = IriSError;

    /// A string in place of a triple expression is a reference to its label
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(TripleExpr::Ref(TripleExprLabel::try_from(s)?))
    }
}

impl SerializeStringOrStruct for TripleExpr {
    fn serialize_string_or_struct<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match &self {
            TripleExpr::Ref(r) => r.serialize(serializer),
            _ => self.serialize(serializer),
        }
    }
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
#[serde(transparent)]
pub struct TripleExprWrapper {
    #[serde(
        serialize_with = "serialize_string_or_struct",
        deserialize_with = "deserialize_string_or_struct"
    )]
    pub te: TripleExpr,
}

impl TripleExprWrapper {}

impl DerefIri for TripleExprWrapper {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        let te = self.te.deref_iri(base, prefixmap)?;
        Ok(TripleExprWrapper { te })
    }
}

impl From<TripleExpr> for TripleExprWrapper {
    fn from(value: TripleExpr) -> Self {
        Self { te: value }
    }
}

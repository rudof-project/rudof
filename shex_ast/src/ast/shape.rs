use prefixmap::PrefixMap;
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};

use crate::{Annotation, SemAct, ShapeExprLabel, TripleExpr, TripleExprWrapper};
use prefixmap::error::DerefError;
use prefixmap::{DerefIri, IriRef};

#[derive(Deserialize, Serialize, Debug, Default, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Vec<IriRef>>,

    /// Like `closed`, for the triples that are not in the graph, but that have a reifier
    #[serde(default, rename = "closedNonAsserted", skip_serializing_if = "Option::is_none")]
    pub closed_non_asserted: Option<bool>,

    /// Like `extra`, for the triples that are not in the graph, but that have a reifier
    #[serde(default, rename = "extraNonAsserted", skip_serializing_if = "Option::is_none")]
    pub extra_non_asserted: Option<Vec<IriRef>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<TripleExprWrapper>,

    #[serde(default, rename = "semActs", skip_serializing_if = "Option::is_none")]
    pub sem_acts: Option<Vec<SemAct>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Vec<Annotation>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<Vec<ShapeExprLabel>>,
}

impl Shape {
    pub fn new(closed: Option<bool>, extra: Option<Vec<IriRef>>, expression: Option<TripleExpr>) -> Self {
        Shape {
            closed,
            extra,
            closed_non_asserted: None,
            extra_non_asserted: None,
            expression: expression.map(Into::into),
            sem_acts: None,
            annotations: None,
            extends: None,
        }
    }

    #[must_use]
    pub fn with_expression(mut self, expression: TripleExpr) -> Self {
        self.expression = Some(expression.into());
        self
    }

    #[must_use]
    pub fn with_sem_acts(mut self, sem_acts: Option<Vec<SemAct>>) -> Self {
        self.sem_acts = sem_acts;
        self
    }

    #[must_use]
    pub fn with_closed_non_asserted(mut self, closed: Option<bool>) -> Self {
        self.closed_non_asserted = closed;
        self
    }

    #[must_use]
    pub fn with_extra_non_asserted(mut self, extra: Option<Vec<IriRef>>) -> Self {
        self.extra_non_asserted = extra;
        self
    }

    pub fn annotations(&self) -> Option<impl Iterator<Item = &Annotation>> {
        self.annotations.as_ref().map(|anns| anns.iter())
    }

    pub fn has_annotations(&self) -> bool {
        self.annotations.is_some()
    }

    #[must_use]
    pub fn with_annotations(mut self, annotations: Option<Vec<Annotation>>) -> Self {
        self.annotations = annotations;
        self
    }

    pub fn add_annotation(&mut self, annotation: Annotation) {
        if let Some(annotations) = &mut self.annotations {
            annotations.push(annotation)
        } else {
            self.annotations = Some(vec![annotation])
        }
    }

    #[must_use]
    pub fn with_extends(mut self, extends: Option<Vec<ShapeExprLabel>>) -> Self {
        self.extends = extends;
        self
    }

    pub fn add_extend(&mut self, extend: ShapeExprLabel) {
        match &mut self.extends {
            None => self.extends = Some(vec![extend]),
            Some(es) => es.push(extend),
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed.unwrap_or(false)
    }

    pub fn is_closed_non_asserted(&self) -> bool {
        self.closed_non_asserted.unwrap_or(false)
    }

    pub fn triple_expr(&self) -> Option<TripleExpr> {
        self.expression.as_ref().map(|tew| tew.te.clone())
    }

    pub fn extends(&self) -> Vec<&ShapeExprLabel> {
        match &self.extends {
            None => Vec::new(),
            Some(extends) => extends.iter().collect(),
        }
    }
}

impl DerefIri for Shape {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        let shape = Shape {
            closed: self.closed,
            extra: self.extra.deref_iri(base, prefixmap)?,
            closed_non_asserted: self.closed_non_asserted,
            extra_non_asserted: self.extra_non_asserted.deref_iri(base, prefixmap)?,
            expression: self.expression.deref_iri(base, prefixmap)?,
            sem_acts: self.sem_acts.deref_iri(base, prefixmap)?,
            annotations: self.annotations.deref_iri(base, prefixmap)?,
            extends: self.extends.deref_iri(base, prefixmap)?,
        };
        Ok(shape)
    }
}

use super::shape_expr::{ShapeExpr, ShapeExprWrapper};
use prefixmap::error::DerefError;
use prefixmap::{DerefIri, PrefixMap};
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};

/// A block `{| R |}`: a constraint on the reifiers of a triple.
///
/// Each reifier of the triple must belong to one block. Without `min` and `max`, a block has one reifier.
#[derive(Deserialize, Serialize, Debug, Default, PartialEq, Clone)]
#[serde(from = "Repr", into = "Repr")]
pub struct ReifierConstraint {
    /// `None` accepts any reifier
    pub shape_expr: Option<Box<ShapeExpr>>,
    pub min: Option<i32>,
    pub max: Option<i32>,
}

impl ReifierConstraint {
    pub fn new(shape_expr: Option<ShapeExpr>) -> Self {
        ReifierConstraint {
            shape_expr: shape_expr.map(Box::new),
            min: None,
            max: None,
        }
    }

    #[must_use]
    pub fn with_min(mut self, min: Option<i32>) -> Self {
        self.min = min;
        self
    }

    #[must_use]
    pub fn with_max(mut self, max: Option<i32>) -> Self {
        self.max = max;
        self
    }
}

impl DerefIri for ReifierConstraint {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        Ok(ReifierConstraint {
            shape_expr: self.shape_expr.deref_iri(base, prefixmap)?,
            min: self.min,
            max: self.max,
        })
    }
}

/// The form in ShExJ, which has a `type`
#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "type", deny_unknown_fields)]
enum Repr {
    ReifierConstraint {
        #[serde(default, rename = "shapeExpr", skip_serializing_if = "Option::is_none")]
        shape_expr: Option<Box<ShapeExprWrapper>>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<i32>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<i32>,
    },
}

impl From<Repr> for ReifierConstraint {
    fn from(repr: Repr) -> Self {
        let Repr::ReifierConstraint { shape_expr, min, max } = repr;
        ReifierConstraint {
            shape_expr: shape_expr.map(|w| Box::new(w.se)),
            min,
            max,
        }
    }
}

impl From<ReifierConstraint> for Repr {
    fn from(rc: ReifierConstraint) -> Self {
        Repr::ReifierConstraint {
            shape_expr: rc.shape_expr.map(|se| Box::new((*se).into())),
            min: rc.min,
            max: rc.max,
        }
    }
}

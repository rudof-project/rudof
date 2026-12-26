use crate::CoShaMoError;
use tracing::debug;

/// Options of the conversions to CoShaMo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConversionOptions {
    lossy: bool,
    outline: bool,
    conformance_only: bool,
    ignore_value_constraints: bool,
}

impl ConversionOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Skips the features that the model cannot represent but that do not hide a property or its
    /// value constraint, for example `CLOSED` or semantic actions. By default, they are errors.
    ///
    /// The result of a lossy conversion can accept more or fewer nodes than the original.
    #[must_use]
    pub fn with_lossy(mut self, lossy: bool) -> Self {
        self.lossy = lossy;
        self
    }

    /// Same as [`Self::with_lossy`], and also skips the value constraints that the model cannot
    /// represent, such as `EXTERNAL`. The result is for a diagram or a query, not for validation.
    #[must_use]
    pub fn with_outline(mut self, outline: bool) -> Self {
        self.outline = outline;
        self
    }

    /// Skips the features that the model cannot represent and that do not change which nodes conform
    /// to a shape: `start`, annotations, messages, severities and the targets that are not classes.
    /// By default, they are errors.
    #[must_use]
    pub fn with_conformance_only(mut self, conformance_only: bool) -> Self {
        self.conformance_only = conformance_only;
        self
    }

    /// Converts every value constraint to [`ValueConstraint::Any`](crate::ValueConstraint::Any).
    #[must_use]
    pub fn with_ignore_value_constraints(mut self, ignore: bool) -> Self {
        self.ignore_value_constraints = ignore;
        self
    }

    pub fn lossy(&self) -> bool {
        self.lossy || self.outline
    }

    pub fn conformance_only(&self) -> bool {
        self.conformance_only
    }

    pub fn ignore_value_constraints(&self) -> bool {
        self.ignore_value_constraints
    }

    /// Reports a feature that a lossy conversion can skip.
    pub(crate) fn unsupported(&self, feature: &str) -> Result<(), CoShaMoError> {
        if self.lossy() {
            debug!("Skipped in a lossy conversion to CoShaMo: {feature}");
            Ok(())
        } else {
            Err(CoShaMoError::not_implemented(feature))
        }
    }

    /// Reports a value constraint that only an outline can skip.
    pub(crate) fn unsupported_constraint(&self, feature: &str) -> Result<(), CoShaMoError> {
        if self.outline {
            self.unsupported(feature)
        } else {
            Err(CoShaMoError::not_implemented(feature))
        }
    }

    /// Same as [`Self::unsupported`], if `present` is true.
    pub(crate) fn unsupported_if(&self, present: bool, feature: &str) -> Result<(), CoShaMoError> {
        if present { self.unsupported(feature) } else { Ok(()) }
    }

    /// Same as [`Self::unsupported_if`], for a feature that does not change which nodes conform.
    pub(crate) fn unsupported_info_if(&self, present: bool, feature: &str) -> Result<(), CoShaMoError> {
        self.unsupported_if(present && !self.conformance_only, feature)
    }
}

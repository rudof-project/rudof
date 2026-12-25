use crate::CoShaMoError;
use tracing::debug;

/// Options of the conversions to CoShaMo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConversionOptions {
    lossy: bool,
    ignore_value_constraints: bool,
}

impl ConversionOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Skips the features that the model cannot represent but that do not hide a property or its
    /// value constraint, for example `CLOSED` or annotations. By default, they are errors.
    ///
    /// The result of a lossy conversion can accept more or fewer nodes than the original.
    #[must_use]
    pub fn with_lossy(mut self, lossy: bool) -> Self {
        self.lossy = lossy;
        self
    }

    /// Converts every value constraint to [`ValueConstraint::Any`](crate::ValueConstraint::Any).
    #[must_use]
    pub fn with_ignore_value_constraints(mut self, ignore: bool) -> Self {
        self.ignore_value_constraints = ignore;
        self
    }

    pub fn lossy(&self) -> bool {
        self.lossy
    }

    pub fn ignore_value_constraints(&self) -> bool {
        self.ignore_value_constraints
    }

    /// Reports a feature that a lossy conversion can skip.
    pub(crate) fn unsupported(&self, feature: &str) -> Result<(), CoShaMoError> {
        if self.lossy {
            debug!("Skipped in a lossy conversion to CoShaMo: {feature}");
            Ok(())
        } else {
            Err(CoShaMoError::not_implemented(feature))
        }
    }

    /// Same as [`Self::unsupported`], if `present` is true.
    pub(crate) fn unsupported_if(&self, present: bool, feature: &str) -> Result<(), CoShaMoError> {
        if present { self.unsupported(feature) } else { Ok(()) }
    }
}

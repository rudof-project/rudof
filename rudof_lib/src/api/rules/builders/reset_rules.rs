use crate::{Rudof, api::rules::RulesOperations};

/// Builder for the `reset_rules` operation.
pub struct ResetRulesBuilder<'a> {
    rudof: &'a mut Rudof,
}

impl<'a> ResetRulesBuilder<'a> {
    /// Called by `Rudof::reset_rules()`.
    pub(crate) fn new(rudof: &'a mut Rudof) -> Self {
        Self { rudof }
    }

    /// Forgets the loaded rule set.
    pub fn execute(self) {
        <Rudof as RulesOperations>::reset_rules(self.rudof);
    }
}

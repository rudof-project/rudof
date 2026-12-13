use crate::{
    Result, Rudof,
    api::rules::RulesOperations,
    formats::{InputSpec, RulesFormat},
};

/// Builder for the `load_rules` operation.
pub struct LoadRulesBuilder<'a> {
    rudof: &'a mut Rudof,
    rules: &'a InputSpec,
    rules_format: Option<&'a RulesFormat>,
    base: Option<&'a str>,
}

impl<'a> LoadRulesBuilder<'a> {
    /// Called by `Rudof::load_rules()`.
    pub(crate) fn new(rudof: &'a mut Rudof, rules: &'a InputSpec) -> Self {
        Self {
            rudof,
            rules,
            rules_format: None,
            base: None,
        }
    }

    /// Sets the format of the rule set.
    pub fn with_rules_format(mut self, rules_format: &'a RulesFormat) -> Self {
        self.rules_format = Some(rules_format);
        self
    }

    /// Sets the base IRI for the relative IRIs of the rule set.
    pub fn with_base(mut self, base: &'a str) -> Self {
        self.base = Some(base);
        self
    }

    /// Loads and compiles the rule set.
    pub fn execute(self) -> Result<()> {
        <Rudof as RulesOperations>::load_rules(self.rudof, self.rules, self.rules_format, self.base)
    }
}

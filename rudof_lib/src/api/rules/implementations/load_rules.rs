use crate::{
    Result, Rudof,
    errors::RulesError,
    formats::{InputSpec, RulesFormat},
    utils::{PrefixDirective, default_prefix_header},
};
use rudof_rl::{RuleSetIR, RuleSetParser};
use std::io::Read;

pub fn load_rules(
    rudof: &mut Rudof,
    rules: &InputSpec,
    rules_format: Option<&RulesFormat>,
    base: Option<&str>,
) -> Result<()> {
    let rules_format = rules_format.copied().unwrap_or_default();
    let source_name = rules.source_name();
    let read_error = |error: String| RulesError::FailedReadingRules {
        source_name: source_name.clone(),
        error,
    };
    let mut content = String::new();
    rules
        .open_read(Some(rules_format.mime_type()), "Rules")
        .map_err(|e| read_error(e.to_string()))?
        .read_to_string(&mut content)
        .map_err(|e| read_error(e.to_string()))?;

    // Relative IRIs resolve against the location of the rules, unless a base is given.
    let guessed_base = match (base, rules) {
        (None, InputSpec::Path(_) | InputSpec::Url(_)) => rules.guess_base().ok(),
        _ => None,
    };
    let base = base.or(guessed_base.as_deref());

    let RulesFormat::Srl = rules_format;
    let header = default_prefix_header(rudof, &content, PrefixDirective::Sparql);
    let rule_set =
        RuleSetParser::parse(&format!("{header}{content}"), base).map_err(|e| RulesError::FailedParsingRules {
            source_name: source_name.clone(),
            error: e.to_string(),
        })?;
    let ir = RuleSetIR::compile(&rule_set).map_err(|e| RulesError::FailedCompilingRules {
        source_name: source_name.clone(),
        error: e.to_string(),
    })?;
    rudof.rules = Some(ir);
    Ok(())
}

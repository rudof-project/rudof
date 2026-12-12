use crate::errors::RulesError;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// How the inference engine computes the inferred triples.
pub use rudof_rl::InferenceStrategy;

/// Formats of rule sets.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum RulesFormat {
    /// The compact syntax of SPARQL 1.2 RL.
    #[default]
    Srl,
}

impl RulesFormat {
    const FORMATS: &'static [(&'static [&'static str], RulesFormat)] = &[(&["srl", "sparql-rl"], RulesFormat::Srl)];

    /// The media type of the format, for content negotiation.
    pub fn mime_type(&self) -> &'static str {
        match self {
            RulesFormat::Srl => "text/plain",
        }
    }
}

impl Display for RulesFormat {
    fn fmt(&self, dest: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            RulesFormat::Srl => write!(dest, "srl"),
        }
    }
}

impl FromStr for RulesFormat {
    type Err = RulesError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::FORMATS
            .iter()
            .find(|(aliases, _)| aliases.iter().any(|a| a.eq_ignore_ascii_case(s)))
            .map(|(_, format)| *format)
            .ok_or_else(|| RulesError::UnsupportedRulesFormat {
                format: s.to_owned(),
                formats: Self::FORMATS
                    .iter()
                    .flat_map(|(aliases, _)| aliases.iter())
                    .map(ToString::to_string)
                    .collect(),
            })
    }
}

use crate::types::LanguageRange;
use std::fmt::{Display, Formatter};

/// The condition specified by sh:languageIn is that the allowed language tags
/// for each value node are limited by a given list of language tags.
///
/// https://www.w3.org/TR/shacl/#LanguageInConstraintComponent
#[derive(Debug, Clone)]
pub struct LanguageIn {
    langs: Vec<LanguageRange>,
}

impl LanguageIn {
    pub fn new(langs: Vec<LanguageRange>) -> Self {
        LanguageIn { langs }
    }

    pub fn langs(&self) -> &Vec<LanguageRange> {
        &self.langs
    }
}

impl Display for LanguageIn {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let langs = self
            .langs()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        write!(f, "LanguageIn: [{langs}]")
    }
}

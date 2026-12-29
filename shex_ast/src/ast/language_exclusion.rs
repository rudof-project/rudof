use crate::LangOrWildcard;
use rudof_rdf::rdf_core::term::literal::{BaseDirection, Lang};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use std::fmt::Display;

/// Without a base direction, an exclusion excludes the language with any direction.
#[derive(Debug, PartialEq, Clone)]
pub enum LanguageExclusion {
    Language {
        language_tag: Lang,
        base_direction: Option<BaseDirection>,
    },
    LanguageStem {
        stem: LangOrWildcard,
        base_direction: Option<BaseDirection>,
    },
}

impl LanguageExclusion {
    pub fn language(language_tag: Lang) -> Self {
        LanguageExclusion::Language {
            language_tag,
            base_direction: None,
        }
    }

    pub fn language_stem(stem: Lang) -> Self {
        LanguageExclusion::LanguageStem {
            stem: LangOrWildcard::Lang(stem),
            base_direction: None,
        }
    }
}

impl Serialize for LanguageExclusion {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            LanguageExclusion::Language {
                language_tag,
                base_direction: None,
            } => serializer.serialize_str(&language_tag.to_string()),
            LanguageExclusion::Language {
                language_tag,
                base_direction: Some(direction),
            } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "Language")?;
                map.serialize_entry("languageTag", language_tag)?;
                map.serialize_entry("baseDirection", direction)?;
                map.end()
            },
            LanguageExclusion::LanguageStem { stem, base_direction } => {
                let mut map = serializer.serialize_map(None)?;
                map.serialize_entry("type", "LanguageStem")?;
                map.serialize_entry("stem", stem)?;
                if let Some(direction) = base_direction {
                    map.serialize_entry("baseDirection", direction)?;
                }
                map.end()
            },
        }
    }
}

impl Display for LanguageExclusion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LanguageExclusion::Language {
                language_tag,
                base_direction,
            } => write!(f, "{}", language_text(language_tag.as_str(), *base_direction)),
            LanguageExclusion::LanguageStem { stem, base_direction } => {
                write!(f, "{}", language_stem_text(stem, *base_direction))
            },
        }
    }
}

/// `@ar` or `@ar--rtl`
pub(crate) fn language_text(lang: &str, direction: Option<BaseDirection>) -> String {
    match direction {
        None => format!("@{lang}"),
        Some(direction) => format!("@{lang}--{direction}"),
    }
}

/// `@ar~`, `@ar--rtl~`, `@~`, `@--rtl`, or `.` for the wildcard
pub(crate) fn language_stem_text(stem: &LangOrWildcard, direction: Option<BaseDirection>) -> String {
    match (stem, direction) {
        (LangOrWildcard::Lang(lang), direction) => format!("{}~", language_text(lang.as_str(), direction)),
        (LangOrWildcard::AnyLang, Some(direction)) => language_text("", Some(direction)),
        (LangOrWildcard::AnyLang, None) => "@~".to_owned(),
        (LangOrWildcard::Wildcard, _) => ".".to_owned(),
    }
}

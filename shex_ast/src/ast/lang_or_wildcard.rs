use rudof_rdf::rdf_core::term::literal::Lang;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, PartialEq, Clone)]
pub enum LangOrWildcard {
    Lang(Lang),
    /// `@~`: any literal with a language tag. It is the empty string in ShExJ.
    AnyLang,
    /// `.`: any value. It only has a meaning in a range with exclusions.
    Wildcard,
}

impl LangOrWildcard {
    pub fn lang(lang: Lang) -> LangOrWildcard {
        LangOrWildcard::Lang(lang)
    }

    pub fn wildcard() -> LangOrWildcard {
        LangOrWildcard::Wildcard
    }
}
#[derive(Error, Debug, PartialEq, Clone)]
pub enum LangOrWildcardParseError {
    #[error("Invalid language tag")]
    InvalidLang { tag: String, error: String },
}

impl FromStr for LangOrWildcard {
    type Err = LangOrWildcardParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lang = Lang::new(s).map_err(|e| LangOrWildcardParseError::InvalidLang {
            tag: s.to_owned(),
            error: e.to_string(),
        })?;
        Ok(LangOrWildcard::Lang(lang))
    }
}

impl Serialize for LangOrWildcard {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            LangOrWildcard::Lang(lang) => serializer.serialize_str(&lang.to_string()),
            LangOrWildcard::AnyLang => serializer.serialize_str(""),
            LangOrWildcard::Wildcard => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("type", "Wildcard")?;
                map.end()
            },
        }
    }
}

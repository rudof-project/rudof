use rudof_rdf::rdf_core::term::literal::Lang;
use std::fmt::{Display, Formatter};

/// A member of `sh:languageIn`. SHACL compares it with `langMatches` of SPARQL, so it is a basic
/// language range of RFC 4647: a language tag, or `*` for any language.
///
/// Other strings are kept as they are, because they are valid in SHACL but match no language.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LanguageRange(String);

impl LanguageRange {
    pub fn new(range: &str) -> Self {
        match Lang::new(range) {
            Ok(lang) => lang.into(),
            Err(_) => Self(range.to_owned()),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it is `*`, which matches every language.
    pub fn is_any(&self) -> bool {
        self.0 == "*"
    }

    /// The language tag, or `None` for `*` and for the strings that are not tags.
    pub fn as_lang(&self) -> Option<Lang> {
        Lang::new(self.as_str()).ok()
    }

    /// Whether `lang` is this language or a variant of it. For example, `en` matches `en-US`.
    pub fn matches(&self, lang: &Lang) -> bool {
        if self.is_any() {
            return true;
        }
        let (range, lang) = (self.0.to_ascii_lowercase(), lang.as_str().to_ascii_lowercase());
        lang.strip_prefix(&range)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    }
}

impl From<Lang> for LanguageRange {
    fn from(lang: Lang) -> Self {
        Self(lang.as_str().to_owned())
    }
}

impl Display for LanguageRange {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_as_lang_matches() {
        for (range, lang, expected) in [
            ("en", "en", true),
            ("EN", "en-us", true),
            ("en-US", "en", false),
            ("en", "eng", false),
            ("*", "en", true),
            ("en_US", "en-US", false),
            ("", "en", false),
        ] {
            let lang = Lang::new(lang).unwrap();
            assert_eq!(LanguageRange::new(range).matches(&lang), expected, "{range} {lang}");
        }
    }
}

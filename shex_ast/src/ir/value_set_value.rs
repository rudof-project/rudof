use super::object_value::ObjectValue;
use crate::ir::exclusion::{IriExclusion, LanguageExclusion, LiteralExclusion};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::{
    Object,
    literal::{BaseDirection, ConcreteLiteral, Lang},
};
use serde::{Deserialize, Serialize};
use std::fmt::Display;

#[derive(Debug, PartialEq, Eq, Hash, Clone, Serialize, Deserialize)]
pub enum ValueSetValue {
    IriStem {
        stem: IriS,
    },
    IriStemRange {
        stem: IriOrWildcard,
        exclusions: Option<Vec<IriExclusion>>,
    },
    LiteralStem {
        stem: String,
    },
    LiteralStemRange {
        stem: StringOrWildcard,
        exclusions: Option<Vec<LiteralExclusion>>,
    },
    Language {
        language_tag: Lang,
        base_direction: Option<BaseDirection>,
    },
    LanguageStem {
        stem: LangOrWildcard,
        base_direction: Option<BaseDirection>,
    },
    LanguageStemRange {
        stem: LangOrWildcard,
        base_direction: Option<BaseDirection>,
        exclusions: Option<Vec<LanguageExclusion>>,
    },
    ObjectValue(ObjectValue),
}

#[derive(PartialEq, Eq, Clone, Debug, Serialize, Deserialize)]
pub enum StringOrLiteralStem {
    String(String),
    LiteralStem { stem: String },
}

#[derive(PartialEq, Eq, Clone, Debug, Hash, Serialize, Deserialize)]
pub enum IriOrWildcard {
    Iri(IriS),
    Wildcard { type_: String },
}

#[derive(PartialEq, Eq, Clone, Debug, Hash, Serialize, Deserialize)]
pub enum StringOrWildcard {
    String(String),

    // TODO: Document the need for the type_ field
    Wildcard { type_: String },
}

#[derive(PartialEq, Eq, Clone, Debug, Hash, Serialize, Deserialize)]
pub enum LangOrWildcard {
    Lang(Lang),

    /// `@~`: any literal with a language tag
    AnyLang,

    // TODO: Document the need for the type_ field
    Wildcard {
        type_: String,
    },
}

impl Display for LangOrWildcard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LangOrWildcard::Lang(lang) => write!(f, "{lang}"),
            LangOrWildcard::AnyLang | LangOrWildcard::Wildcard { .. } => write!(f, ""),
        }
    }
}

#[derive(PartialEq, Eq, Clone, Debug)]
pub enum StringOrIriStem {
    String(String),
    IriStem { stem: String },
}

impl LangOrWildcard {
    pub(crate) fn matches(&self, lang: &Lang) -> bool {
        match self {
            LangOrWildcard::Lang(stem) => lang_stem_matches(stem.as_str(), lang.as_str()),
            LangOrWildcard::AnyLang | LangOrWildcard::Wildcard { .. } => true,
        }
    }
}

/// The language tag of `object`, when it also has the direction that a value asks for. A value
/// without a direction accepts any direction, and none.
pub(crate) fn tagged(object: &Object, base_direction: Option<BaseDirection>) -> Option<&Lang> {
    match object {
        Object::Literal(ConcreteLiteral::StringLiteral {
            lang: Some(lang),
            direction,
            ..
        }) if base_direction.is_none() || *direction == base_direction => Some(lang),
        _ => None,
    }
}

/// How a base direction is written after a language tag.
pub(crate) fn show_direction(base_direction: Option<BaseDirection>) -> String {
    base_direction.map(|d| format!("--{d}")).unwrap_or_default()
}

fn lang_stem_matches(stem: &str, tag: &str) -> bool {
    let stem_parts: Vec<&str> = stem.split('-').collect();
    let tag_parts: Vec<&str> = tag.split('-').collect();
    if stem_parts.len() > tag_parts.len() {
        return false;
    }
    stem_parts
        .iter()
        .zip(tag_parts.iter())
        .all(|(s, t)| s.eq_ignore_ascii_case(t))
}

impl ValueSetValue {
    pub fn match_value(&self, object: &Object) -> bool {
        match self {
            ValueSetValue::IriStem { stem } => match object {
                Object::Iri(iri_s) => iri_s.as_str().starts_with(stem.as_str()),
                _ => false,
            },
            ValueSetValue::IriStemRange { stem, exclusions } => {
                let matches_stem = match stem {
                    IriOrWildcard::Iri(iri) => match object {
                        Object::Iri(iri_s) => iri_s.as_str().starts_with(iri.as_str()),
                        _ => false,
                    },
                    IriOrWildcard::Wildcard { .. } => true, // Matches everything for now
                };
                if !matches_stem {
                    return false;
                }
                if let Some(exclusions) = exclusions {
                    for ex in exclusions {
                        match ex {
                            IriExclusion::Iri(iri) => {
                                if let Object::Iri(iri_s) = object
                                    && iri_s.as_str() == iri.as_str()
                                {
                                    return false;
                                }
                            },
                            IriExclusion::IriStem(stem) => {
                                if let Object::Iri(iri_s) = object
                                    && iri_s.as_str().starts_with(stem.as_str())
                                {
                                    return false;
                                }
                            },
                        }
                    }
                }
                true
            },
            ValueSetValue::LiteralStem { stem } => match object {
                Object::Literal(lit) => {
                    let str = lit.lexical_form();
                    str.starts_with(stem)
                },
                _ => false,
            },
            ValueSetValue::LiteralStemRange { stem, exclusions } => {
                let matches_stem = match stem {
                    StringOrWildcard::String(s) => match object {
                        Object::Literal(lit) => {
                            let str = lit.lexical_form();
                            str.starts_with(s)
                        },
                        _ => false,
                    },
                    StringOrWildcard::Wildcard { .. } => true, // Matches everything for now
                };
                if !matches_stem {
                    return false;
                }
                if let Some(exclusions) = exclusions {
                    for ex in exclusions {
                        match ex {
                            LiteralExclusion::Literal(s) => {
                                if let Object::Literal(lit) = object {
                                    let str = lit.lexical_form();
                                    if str == *s {
                                        return false;
                                    }
                                }
                            },
                            LiteralExclusion::LiteralStem(stem) => {
                                if let Object::Literal(lit) = object {
                                    let str = lit.lexical_form();
                                    if str.starts_with(stem) {
                                        return false;
                                    }
                                }
                            },
                        }
                    }
                }
                true
            },
            ValueSetValue::Language {
                language_tag,
                base_direction,
            } => tagged(object, *base_direction).is_some_and(|lang| lang == language_tag),
            ValueSetValue::LanguageStem { stem, base_direction } => {
                tagged(object, *base_direction).is_some_and(|lang| stem.matches(lang))
            },
            ValueSetValue::LanguageStemRange {
                stem,
                base_direction,
                exclusions,
            } => {
                let matches_stem = match stem {
                    // `. - @en` also accepts the values without a language tag
                    LangOrWildcard::Wildcard { .. } if base_direction.is_none() => true,
                    _ => tagged(object, *base_direction).is_some_and(|lang| stem.matches(lang)),
                };
                matches_stem && !exclusions.iter().flatten().any(|ex| ex.excludes(object))
            },
            ValueSetValue::ObjectValue(v) => v.match_value(object),
        }
    }

    pub fn show_qualified(&self, prefixmap: &PrefixMap) -> String {
        match self {
            ValueSetValue::IriStem { stem } => format!("{}~", prefixmap.qualify(stem)),
            ValueSetValue::IriStemRange { stem, exclusions } => {
                let mut s = match stem {
                    IriOrWildcard::Iri(iri) => prefixmap.qualify(iri),
                    IriOrWildcard::Wildcard { .. } => "*".to_owned(),
                };
                s.push('~');
                if let Some(exclusions) = exclusions {
                    s.push_str(" - ");
                    let mut first = true;
                    for ex in exclusions {
                        if !first {
                            s.push(' ');
                        }
                        s.push_str(&ex.to_string());
                        first = false;
                    }
                }
                s
            },
            ValueSetValue::LiteralStem { stem } => {
                format!("{stem}~")
            },
            ValueSetValue::LiteralStemRange { stem, exclusions } => {
                let mut s = match stem {
                    StringOrWildcard::String(s) => s.clone(),
                    StringOrWildcard::Wildcard { .. } => "*".to_owned(),
                };
                s.push('~');
                if let Some(exclusions) = exclusions {
                    s.push_str(" - ");
                    let mut first = true;
                    for ex in exclusions {
                        if !first {
                            s.push(' ');
                        }
                        s.push_str(&ex.to_string());
                        first = false;
                    }
                }
                s
            },
            ValueSetValue::Language {
                language_tag,
                base_direction,
            } => {
                format!("@{language_tag}{}", show_direction(*base_direction))
            },
            ValueSetValue::LanguageStem { stem, base_direction } => {
                format!("@{stem}{}~", show_direction(*base_direction))
            },
            ValueSetValue::LanguageStemRange {
                stem,
                base_direction,
                exclusions,
            } => {
                let mut s = match stem {
                    LangOrWildcard::Lang(lang) => lang.to_string(),
                    LangOrWildcard::AnyLang => "@".to_owned(),
                    LangOrWildcard::Wildcard { .. } => "*".to_owned(),
                };
                s.push_str(&show_direction(*base_direction));
                s.push('~');
                if let Some(exclusions) = exclusions {
                    s.push_str(" - ");
                    let mut first = true;
                    for ex in exclusions {
                        if !first {
                            s.push_str(", ");
                        }
                        s.push_str(&ex.to_string());
                        first = false;
                    }
                }
                s
            },
            ValueSetValue::ObjectValue(object_value) => object_value.show_qualified(prefixmap),
        }
    }
}

impl Display for ValueSetValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValueSetValue::IriStem { stem } => write!(f, "{stem}~"),
            ValueSetValue::IriStemRange { stem, exclusions } => {
                match stem {
                    IriOrWildcard::Iri(iri) => write!(f, "{iri}~"),
                    IriOrWildcard::Wildcard { type_ } => write!(f, "*{type_}"),
                }?;
                if let Some(exclusions) = exclusions {
                    write!(f, " EXCEPT ")?;
                    let mut first = true;
                    for ex in exclusions {
                        if !first {
                            write!(f, ", ")?;
                        }
                        write!(f, "{ex}")?;
                        first = false;
                    }
                }
                Ok(())
            },
            ValueSetValue::LiteralStem { stem } => write!(f, "{stem}~"),
            ValueSetValue::LiteralStemRange { stem, exclusions } => {
                match stem {
                    StringOrWildcard::String(s) => write!(f, "{s}~"),
                    StringOrWildcard::Wildcard { type_ } => write!(f, "*{type_}"),
                }?;
                if let Some(exclusions) = exclusions {
                    write!(f, " EXCEPT ")?;
                    let mut first = true;
                    for ex in exclusions {
                        if !first {
                            write!(f, ", ")?;
                        }
                        write!(f, "{ex}")?;
                        first = false;
                    }
                }
                Ok(())
            },
            ValueSetValue::Language {
                language_tag,
                base_direction,
            } => write!(f, "@{language_tag}{}", show_direction(*base_direction)),
            ValueSetValue::LanguageStem { stem, base_direction } => {
                write!(f, "{stem}{}~", show_direction(*base_direction))
            },
            ValueSetValue::LanguageStemRange {
                stem,
                base_direction,
                exclusions,
            } => {
                match stem {
                    LangOrWildcard::Lang(lang) => write!(f, "{lang}{}~", show_direction(*base_direction)),
                    LangOrWildcard::AnyLang => write!(f, "@~"),
                    LangOrWildcard::Wildcard { type_ } => write!(f, "*{type_}"),
                }?;
                if let Some(exclusions) = exclusions {
                    write!(f, " EXCEPT ")?;
                    let mut first = true;
                    for ex in exclusions {
                        if !first {
                            write!(f, ", ")?;
                        }
                        write!(f, "{ex}")?;
                        first = false;
                    }
                }
                Ok(())
            },
            ValueSetValue::ObjectValue(ov) => write!(f, "{ov}"),
        }
    }
}

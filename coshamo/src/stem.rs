use crate::{CoShaMoError, Literal, NodeKind, Pattern, Value};
use crate::{Facet, ValueConstraint};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::Lang;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// The start of the values, as `ex:v~` in ShEx.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stem {
    /// The IRIs that start with a text.
    Iri(IriS),
    /// The literals with a lexical form that starts with a text, and any datatype.
    Literal(String),
    /// The strings in a language or in one of its variants: `en` includes `en-US`, but not `eng`.
    Language(Lang),
}

impl Stem {
    pub fn accepts(&self, value: &Value) -> bool {
        match (self, value) {
            (Stem::Iri(stem), Value::Iri(iri)) => iri.as_str().starts_with(stem.as_str()),
            (Stem::Literal(stem), Value::Literal(literal)) => literal.lexical_form().starts_with(stem),
            (Stem::Language(stem), Value::Literal(literal)) => {
                literal.lang().is_some_and(|lang| is_variant(lang, stem))
            },
            _ => false,
        }
    }

    pub(crate) fn node_kind(&self) -> NodeKind {
        match self {
            Stem::Iri(_) => NodeKind::Iri,
            Stem::Literal(_) | Stem::Language(_) => NodeKind::Literal,
        }
    }

    /// The pattern of the values that start with the text. SHACL has another way for a language.
    pub(crate) fn pattern(&self) -> Result<Option<Pattern>, CoShaMoError> {
        match self {
            Stem::Iri(iri) => starts_with(iri.as_str()).map(Some),
            Stem::Literal(text) => starts_with(text).map(Some),
            Stem::Language(_) => Ok(None),
        }
    }

    /// The stem with the same meaning as a node kind and a pattern, if there is one.
    pub(crate) fn from_pattern(node_kind: NodeKind, pattern: &Pattern) -> Option<Stem> {
        let text = unescape(pattern.regex().strip_prefix('^')?);
        if starts_with(&text).ok()? != *pattern {
            return None;
        }
        match node_kind {
            NodeKind::Iri if text.contains(':') => IriS::from_str(&text).ok().map(Stem::Iri),
            NodeKind::Literal => Some(Stem::Literal(text)),
            _ => None,
        }
    }

    /// True if it is easy to see that no value has both stems.
    pub(crate) fn is_disjoint(&self, other: &Stem) -> bool {
        match (self, other) {
            (Stem::Iri(a), Stem::Iri(b)) => are_different(a.as_str(), b.as_str()),
            (Stem::Literal(a), Stem::Literal(b)) => are_different(a, b),
            (Stem::Language(a), Stem::Language(b)) => !is_variant(a, b) && !is_variant(b, a),
            _ => self.node_kind() != other.node_kind(),
        }
    }
}

impl Display for Stem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Stem::Iri(iri) => write!(f, "[ {iri}~ ]"),
            Stem::Literal(text) => write!(f, "[ {}~ ]", Literal::string(text)),
            Stem::Language(lang) => write!(f, "[ @{lang}~ ]"),
        }
    }
}

impl From<Stem> for ValueConstraint {
    fn from(stem: Stem) -> Self {
        ValueConstraint::Stem(stem)
    }
}

/// The literals with a lexical form and any datatype or language, as the exclusion `- "a"` in ShEx.
pub(crate) fn literals_with_text(text: &str) -> Result<ValueConstraint, CoShaMoError> {
    let pattern = Pattern::new(&format!("{}$", starts_with(text)?.regex()), "")?;
    Ok(ValueConstraint::and([
        ValueConstraint::NodeKind(NodeKind::Literal),
        Facet::Pattern(pattern).into(),
    ]))
}

/// The inverse of [`literals_with_text`].
pub(crate) fn text_of_literals(constraint: &ValueConstraint) -> Option<String> {
    let text = constraint.conjuncts().into_iter().find_map(|conjunct| match conjunct {
        ValueConstraint::Facet(Facet::Pattern(pattern)) => {
            Some(unescape(pattern.regex().strip_prefix('^')?.strip_suffix('$')?))
        },
        _ => None,
    })?;
    (literals_with_text(&text).ok()? == *constraint).then_some(text)
}

pub(crate) fn is_variant(lang: &Lang, stem: &Lang) -> bool {
    let (lang, stem) = (lang.as_str().to_ascii_lowercase(), stem.as_str().to_ascii_lowercase());
    lang.strip_prefix(&stem)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

fn are_different(a: &str, b: &str) -> bool {
    !a.starts_with(b) && !b.starts_with(a)
}

fn starts_with(text: &str) -> Result<Pattern, CoShaMoError> {
    Pattern::new(&format!("^{}", Pattern::new(text, "q")?.regex()), "")
}

/// Removes the backslashes of a regular expression.
fn unescape(regex: &str) -> String {
    let mut chars = regex.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        text.extend(if c == '\\' { chars.next() } else { Some(c) });
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang(tag: &str) -> Stem {
        Stem::Language(Lang::new(tag).unwrap())
    }

    fn iri(iri: &str) -> Stem {
        Stem::Iri(IriS::new_unchecked(iri))
    }

    #[test]
    fn stems_accept_values() {
        let en_us = Value::Literal(Literal::lang_string("a.b", Lang::new("en-US").unwrap()));
        for (stem, expected) in [
            (lang("en"), true),
            (lang("EN-us"), true),
            (lang("en-GB"), false),
            (lang("e"), false),
            (Stem::Literal("a.".to_owned()), true),
            (Stem::Literal("b".to_owned()), false),
            (iri("a.b"), false),
        ] {
            assert_eq!(stem.accepts(&en_us), expected, "{stem}");
        }
        assert!(iri("http://e.org/a").accepts(&Value::Iri(IriS::new_unchecked("http://e.org/ab"))));
    }

    #[test]
    fn disjoint_stems() {
        for (a, b, expected) in [
            (iri("http://e.org/a"), iri("http://e.org/b"), true),
            (iri("http://e.org/a"), iri("http://e.org/ab"), false),
            (iri("http://e.org/a"), lang("en"), true),
            (lang("en"), lang("en-US"), false),
            (lang("en"), lang("eng"), true),
            // "a"@en has both
            (Stem::Literal("a".to_owned()), lang("en"), false),
        ] {
            assert_eq!(a.is_disjoint(&b), expected, "{a} {b}");
            assert_eq!(b.is_disjoint(&a), expected, "{b} {a}");
        }
    }

    #[test]
    fn patterns_round_trip() {
        for stem in [iri("http://e.org/a?b=1#c-"), Stem::Literal("a^$/\\ \n[x]-ñ".to_owned())] {
            let pattern = stem.pattern().unwrap().unwrap();
            assert_eq!(Stem::from_pattern(stem.node_kind(), &pattern), Some(stem));
        }
        // The dot matches any character, and `http` is not an IRI
        for (node_kind, regex) in [
            (NodeKind::Iri, "^http://e.org/"),
            (NodeKind::Iri, "http:"),
            (NodeKind::Iri, "^http"),
            (NodeKind::Literal, "^a|b"),
            (NodeKind::Literal, "^\\d"),
            (NodeKind::BNode, "^a"),
        ] {
            let pattern = Pattern::new(regex, "").unwrap();
            assert_eq!(Stem::from_pattern(node_kind, &pattern), None, "{regex}");
        }
        assert_eq!(
            Stem::from_pattern(NodeKind::Literal, &Pattern::new("^a", "i").unwrap()),
            None
        );
    }

    #[test]
    fn literals_with_a_text() {
        let constraint = literals_with_text("a.$").unwrap();
        assert_eq!(text_of_literals(&constraint).as_deref(), Some("a.$"));
        assert_eq!(text_of_literals(&ValueConstraint::NodeKind(NodeKind::Literal)), None);
    }
}

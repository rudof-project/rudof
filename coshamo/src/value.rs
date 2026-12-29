use crate::CoShaMoError;
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::{BaseDirection, ConcreteLiteral, Lang};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, XsdVocab};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// A member of a value set. Two values are equal if they are the same RDF term, so `1` is not `01`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Value {
    Iri(IriS),
    Literal(Literal),
    TripleTerm(Box<TripleValue>),
}

/// A triple term without blank nodes: their labels have no meaning outside a document.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TripleValue {
    pub subject: IriS,
    pub predicate: IriS,
    pub object: Value,
}

impl From<TripleValue> for Value {
    fn from(triple: TripleValue) -> Self {
        Value::TripleTerm(Box::new(triple))
    }
}

impl Value {
    /// Writes the value as in Turtle. `iri` writes the IRIs.
    pub fn to_turtle(&self, iri: &dyn Fn(&IriS) -> String) -> String {
        match self {
            Value::Iri(value) => iri(value),
            Value::Literal(literal) => literal.to_turtle(iri),
            Value::TripleTerm(triple) => {
                let TripleValue {
                    subject,
                    predicate,
                    object,
                } = &**triple;
                format!("<<( {} {} {} )>>", iri(subject), iri(predicate), object.to_turtle(iri))
            },
        }
    }
}

/// An RDF literal that keeps its lexical form.
///
/// `ConcreteLiteral` has no total order, and some of its variants represent the same RDF term.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Literal {
    lexical_form: String,
    datatype: IriS,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lang: Option<Lang>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    direction: Option<BaseDirection>,
}

impl Literal {
    pub fn new(lexical_form: impl Into<String>, datatype: IriS) -> Self {
        Literal {
            lexical_form: lexical_form.into(),
            datatype,
            lang: None,
            direction: None,
        }
    }

    pub fn string(lexical_form: impl Into<String>) -> Self {
        Self::new(lexical_form, IriS::new_unchecked(XsdVocab::XSD_STRING))
    }

    pub fn lang_string(lexical_form: impl Into<String>, lang: Lang) -> Self {
        Literal {
            lexical_form: lexical_form.into(),
            datatype: IriS::new_unchecked(RdfVocab::RDF_LANG_STRING),
            lang: Some(lang),
            direction: None,
        }
    }

    /// The string with a base direction. It must have a language.
    #[must_use]
    fn with_direction(mut self, direction: BaseDirection) -> Self {
        self.datatype = IriS::new_unchecked(RdfVocab::RDF_DIR_LANG_STRING);
        self.direction = Some(direction);
        self
    }

    pub fn lexical_form(&self) -> &str {
        &self.lexical_form
    }

    pub fn datatype(&self) -> &IriS {
        &self.datatype
    }

    pub fn lang(&self) -> Option<&Lang> {
        self.lang.as_ref()
    }

    /// The base direction of a string in a language.
    pub fn direction(&self) -> Option<BaseDirection> {
        self.direction
    }

    /// `prefixmap` resolves the datatype.
    pub(crate) fn from_concrete(literal: &ConcreteLiteral, prefixmap: &PrefixMap) -> Result<Self, CoShaMoError> {
        if let Some(lang) = literal.lang() {
            let string = Self::lang_string(literal.lexical_form(), lang);
            return Ok(match literal.direction() {
                Some(direction) => string.with_direction(direction),
                None => string,
            });
        }
        let datatype = literal.datatype();
        let datatype = prefixmap
            .resolve_iriref(datatype.clone())
            .map_err(|e| CoShaMoError::UnresolvedName {
                name: datatype.to_string(),
                error: e.to_string(),
            })?;
        Ok(Self::new(literal.lexical_form(), datatype))
    }

    pub(crate) fn to_concrete(&self) -> ConcreteLiteral {
        match (&self.lang, self.datatype.as_str(), self.lexical_form()) {
            (Some(lang), _, text) => match self.direction {
                Some(direction) => ConcreteLiteral::dir_lang_str(text, lang.clone(), direction),
                None => ConcreteLiteral::lang_str(text, lang.clone()),
            },
            (None, XsdVocab::XSD_STRING, text) => ConcreteLiteral::str(text),
            (None, XsdVocab::XSD_BOOLEAN, "true") => ConcreteLiteral::boolean(true),
            (None, XsdVocab::XSD_BOOLEAN, "false") => ConcreteLiteral::boolean(false),
            (None, _, text) => ConcreteLiteral::lit_datatype(text, &IriRef::iri(self.datatype.clone())),
        }
    }

    /// Same as [`Self::to_concrete`], with the value that the lexical form represents.
    pub(crate) fn to_checked_concrete(&self) -> ConcreteLiteral {
        let literal = self.to_concrete();
        literal.clone().into_checked_literal().unwrap_or(literal)
    }

    /// The datatype of a number or a boolean without quotes in Turtle, if `text` is one.
    pub(crate) fn bare_datatype(text: &str) -> Option<IriS> {
        let datatype = if matches!(text, "true" | "false") {
            XsdVocab::XSD_BOOLEAN
        } else {
            let is_digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
            let unsigned = |s: &str| s.strip_prefix(['+', '-']).unwrap_or(s).to_owned();
            let (mantissa, exponent) = match text.split_once(['e', 'E']) {
                Some((mantissa, exponent)) => (unsigned(mantissa), Some(unsigned(exponent))),
                None => (unsigned(text), None),
            };
            let (integer, decimals) = mantissa.split_once('.').unwrap_or((&mantissa, ""));
            let has_digits = !integer.is_empty() || !decimals.is_empty();
            if !has_digits || !is_digits(integer) || !is_digits(decimals) {
                return None;
            }
            match exponent {
                Some(exponent) if !exponent.is_empty() && is_digits(&exponent) => XsdVocab::XSD_DOUBLE,
                None if !mantissa.contains('.') => XsdVocab::XSD_INTEGER,
                None if !decimals.is_empty() => XsdVocab::XSD_DECIMAL,
                // Turtle has no numbers such as `1.` or `1e`
                _ => return None,
            }
        };
        Some(IriS::new_unchecked(datatype))
    }

    /// Writes the literal as in Turtle. `iri` writes its datatype.
    pub fn to_turtle(&self, iri: impl Fn(&IriS) -> String) -> String {
        if Self::bare_datatype(&self.lexical_form).as_ref() == Some(&self.datatype) {
            return self.lexical_form.clone();
        }
        self.to_quoted_turtle(iri)
    }

    /// Same as [`Self::to_turtle`], but a number also has quotes and a datatype.
    pub(crate) fn to_quoted_turtle(&self, iri: impl Fn(&IriS) -> String) -> String {
        let text = format!("\"{}\"", escape(&self.lexical_form));
        match &self.lang {
            Some(lang) => {
                let direction = self.direction.map(|d| format!("--{d}")).unwrap_or_default();
                format!("{text}@{}{direction}", lang.as_str())
            },
            None if self.datatype.as_str() == XsdVocab::XSD_STRING => text,
            None => format!("{text}^^{}", iri(&self.datatype)),
        }
    }

    /// Reads a literal with double quotes, as in Turtle. `iri` reads its datatype.
    pub(crate) fn from_turtle(
        source: &str,
        iri: impl Fn(&str) -> Result<IriS, CoShaMoError>,
    ) -> Result<Self, CoShaMoError> {
        let invalid = |error: &str| CoShaMoError::invalid_document(format!("invalid literal {source}: {error}"));
        let (text, suffix) = unescape(source).ok_or_else(|| invalid("expected \"text\" with valid escapes"))?;
        if suffix.is_empty() {
            Ok(Self::string(text))
        } else if let Some(lang) = suffix.strip_prefix('@') {
            let (lang, direction) = match lang.split_once("--") {
                Some((lang, direction)) => (lang, Some(direction)),
                None => (lang, None),
            };
            let lang = Lang::new(lang).map_err(|e| invalid(&e.to_string()))?;
            let string = Self::lang_string(text, lang);
            match direction {
                Some(direction) => {
                    let direction = direction
                        .parse::<BaseDirection>()
                        .map_err(|e| invalid(&e.to_string()))?;
                    Ok(string.with_direction(direction))
                },
                None => Ok(string),
            }
        } else if let Some(datatype) = suffix.strip_prefix("^^") {
            Ok(Self::new(text, iri(datatype)?))
        } else {
            Err(invalid("expected @language or ^^datatype after the text"))
        }
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Iri(iri) => write!(f, "{iri}"),
            Value::Literal(literal) => write!(f, "{literal}"),
            Value::TripleTerm(_) => f.write_str(&self.to_turtle(&|iri| format!("<{iri}>"))),
        }
    }
}

impl Display for Literal {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_turtle(|iri| format!("<{iri}>")))
    }
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

/// The text between the quotes, and what follows them.
fn unescape(source: &str) -> Option<(String, &str)> {
    let mut chars = source.strip_prefix('"')?.chars();
    let mut text = String::new();
    loop {
        match chars.next()? {
            '"' => return Some((text, chars.as_str())),
            '\\' => text.push(match chars.next()? {
                't' => '\t',
                'b' => '\u{8}',
                'n' => '\n',
                'r' => '\r',
                'f' => '\u{c}',
                c @ ('"' | '\'' | '\\') => c,
                'u' => code_point(&mut chars, 4)?,
                'U' => code_point(&mut chars, 8)?,
                _ => return None,
            }),
            c => text.push(c),
        }
    }
}

fn code_point(chars: &mut std::str::Chars<'_>, digits: usize) -> Option<char> {
    let code = (0..digits).try_fold(0u32, |code, _| Some(code * 16 + chars.next()?.to_digit(16)?))?;
    char::from_u32(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_literals() {
        for (text, datatype) in [
            ("true", Some(XsdVocab::XSD_BOOLEAN)),
            ("-01", Some(XsdVocab::XSD_INTEGER)),
            ("+1.50", Some(XsdVocab::XSD_DECIMAL)),
            (".5", Some(XsdVocab::XSD_DECIMAL)),
            ("1e0", Some(XsdVocab::XSD_DOUBLE)),
            ("-1.E-10", Some(XsdVocab::XSD_DOUBLE)),
            ("True", None),
            ("1.", None),
            ("", None),
            ("-", None),
            (".", None),
            ("1e", None),
            ("e1", None),
            ("1.2.3", None),
            ("INF", None),
        ] {
            assert_eq!(
                Literal::bare_datatype(text),
                datatype.map(IriS::new_unchecked),
                "{text}"
            );
        }
    }

    #[test]
    fn literals_round_trip() {
        let read_iri = |iri: &str| Ok(IriS::new_unchecked(iri.trim_matches(['<', '>'])));
        for source in [
            r#""a""#,
            r#""a \"b\" \\ \t\n\r\u0000 ñ 'c' @en""#,
            r#""a"@en-US"#,
            r#""a"@ar--rtl"#,
            r#""1"^^<http://www.w3.org/2001/XMLSchema#byte>"#,
            r#""x"^^<http://www.w3.org/2001/XMLSchema#integer>"#,
            r#""1"^^<http://www.w3.org/2001/XMLSchema#boolean>"#,
        ] {
            assert_eq!(Literal::from_turtle(source, read_iri).unwrap().to_string(), source);
        }
        assert_eq!(
            Literal::from_turtle(r#""\u00F1\U0001F600\b\f\'""#, read_iri)
                .unwrap()
                .lexical_form(),
            "ñ😀\u{8}\u{c}'"
        );
        for source in [
            "a",
            r#""a"#,
            r#""a"b"#,
            r#""a"@"#,
            r#""a"@1"#,
            r#""\x""#,
            r#""\u12""#,
            r#""\uD800""#,
        ] {
            assert!(
                Literal::from_turtle(source, read_iri).is_err(),
                "{source} should be rejected"
            );
        }
    }
}

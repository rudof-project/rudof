use crate::{CoShaMoError, Literal, ValueConstraint};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::NumericLiteral;
use rudof_rdf::rdf_core::utils::RDFRegex;
use rudof_rdf::rdf_core::vocabs::XsdVocab;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt::{Display, Formatter};
use std::mem::discriminant;

/// A restriction on the text of a value or on its order.
///
/// The length and the pattern of a literal are about its lexical form, and the ones of an IRI are
/// about the IRI. No blank node satisfies them, as in SHACL. The digits and the bounds that are
/// numbers are only for numeric literals.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Facet {
    MinLength(u32),
    MaxLength(u32),
    Pattern(Pattern),
    MinInclusive(Bound),
    MinExclusive(Bound),
    MaxInclusive(Bound),
    MaxExclusive(Bound),
    /// SHACL does not have it.
    TotalDigits(u32),
    /// SHACL does not have it.
    FractionDigits(u32),
}

impl Facet {
    /// True for the facets about the text of a value.
    pub fn is_string_facet(&self) -> bool {
        matches!(self, Facet::MinLength(_) | Facet::MaxLength(_) | Facet::Pattern(_))
    }

    /// The facet that satisfies both facets, if one is enough.
    pub(crate) fn and(&self, other: &Facet) -> Option<Facet> {
        let first = |ordering| match (self.cmp_values(other)?, ordering) {
            (Ordering::Equal, _) => Some(self.clone()),
            (actual, expected) => Some(if actual == expected { self } else { other }.clone()),
        };
        match self {
            _ if discriminant(self) != discriminant(other) => None,
            Facet::Pattern(_) => (self == other).then(|| self.clone()),
            Facet::MinLength(_) | Facet::MinInclusive(_) | Facet::MinExclusive(_) => first(Ordering::Greater),
            Facet::MaxLength(_)
            | Facet::MaxInclusive(_)
            | Facet::MaxExclusive(_)
            | Facet::TotalDigits(_)
            | Facet::FractionDigits(_) => first(Ordering::Less),
        }
    }

    fn cmp_values(&self, other: &Facet) -> Option<Ordering> {
        match (self.bound(), other.bound()) {
            (Some(a), Some(b)) if a == b => Some(Ordering::Equal),
            (Some(a), Some(b)) => a.number()?.partial_cmp(&b.number()?),
            _ => Some(self.cmp(other)),
        }
    }

    fn bound(&self) -> Option<&Bound> {
        match self {
            Facet::MinInclusive(bound)
            | Facet::MinExclusive(bound)
            | Facet::MaxInclusive(bound)
            | Facet::MaxExclusive(bound) => Some(bound),
            _ => None,
        }
    }
}

impl Display for Facet {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Facet::MinLength(n) => write!(f, "MINLENGTH {n}"),
            Facet::MaxLength(n) => write!(f, "MAXLENGTH {n}"),
            Facet::Pattern(p) => write!(f, "/{}/{}", p.regex, p.flags),
            Facet::MinInclusive(bound) => write!(f, "MININCLUSIVE {}", bound.0),
            Facet::MinExclusive(bound) => write!(f, "MINEXCLUSIVE {}", bound.0),
            Facet::MaxInclusive(bound) => write!(f, "MAXINCLUSIVE {}", bound.0),
            Facet::MaxExclusive(bound) => write!(f, "MAXEXCLUSIVE {}", bound.0),
            Facet::TotalDigits(n) => write!(f, "TOTALDIGITS {n}"),
            Facet::FractionDigits(n) => write!(f, "FRACTIONDIGITS {n}"),
        }
    }
}

impl From<Facet> for ValueConstraint {
    fn from(facet: Facet) -> Self {
        ValueConstraint::Facet(facet)
    }
}

/// The length that every value must have, if the constraints require an exact one.
pub(crate) fn exact_length(conjuncts: &[&ValueConstraint]) -> Option<u32> {
    let find = |get: fn(&Facet) -> Option<u32>| {
        conjuncts.iter().find_map(|conjunct| match conjunct {
            ValueConstraint::Facet(facet) => get(facet),
            _ => None,
        })
    };
    let min = find(|facet| match facet {
        Facet::MinLength(n) => Some(*n),
        _ => None,
    });
    let max = find(|facet| match facet {
        Facet::MaxLength(n) => Some(*n),
        _ => None,
    });
    min.filter(|_| min == max)
}

/// A regular expression that matches a part of the text, unless it has `^` or `$`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pattern {
    regex: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    flags: String,
}

impl Pattern {
    /// `flags` can have the letters `s`, `m`, `i`, `x` and `q`. The flag `q` disappears, because
    /// ShEx does not have it: the pattern escapes the text instead.
    pub fn new(regex: &str, flags: &str) -> Result<Self, CoShaMoError> {
        let compiled = RDFRegex::new(regex, Some(flags)).map_err(|e| CoShaMoError::InvalidPattern {
            pattern: regex.to_owned(),
            error: e.to_string(),
        })?;
        let mut flags: Vec<char> = flags.chars().filter(|flag| *flag != 'q').collect();
        flags.sort_unstable();
        flags.dedup();
        // In ShExC, a slash needs an escape that means nothing in the regular expression
        let mut regex = String::new();
        let mut chars = compiled.source().chars();
        while let Some(c) = chars.next() {
            let escaped = if c == '\\' { chars.next() } else { None };
            if escaped != Some('/') {
                regex.push(c);
            }
            regex.extend(escaped);
        }
        Ok(Pattern {
            regex,
            flags: flags.into_iter().collect(),
        })
    }

    pub fn regex(&self) -> &str {
        &self.regex
    }

    /// The flags, or `None` if there are no flags.
    pub fn flags(&self) -> Option<&str> {
        (!self.flags.is_empty()).then_some(&self.flags)
    }
}

/// The minimum or the maximum of a facet.
///
/// The comparisons do not use the datatype of a number, so a bound does not keep it: `5`, `5.0` and
/// `5E0` are the same bound.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "Literal", into = "Literal")]
pub struct Bound(Literal);

impl Bound {
    pub fn new(literal: Literal) -> Self {
        let bound = Bound(literal);
        let Some(number) = bound.number().and_then(|n| n.to_decimal()) else {
            return bound;
        };
        let number = number.normalize().to_string();
        let datatype = if number.contains('.') {
            XsdVocab::XSD_DECIMAL
        } else {
            XsdVocab::XSD_INTEGER
        };
        Bound(Literal::new(number, IriS::new_unchecked(datatype)))
    }

    pub(crate) fn from_number(number: &NumericLiteral) -> Self {
        Self::new(Literal::new(
            number.lexical_form(),
            IriS::new_unchecked(number.datatype()),
        ))
    }

    pub fn literal(&self) -> &Literal {
        &self.0
    }

    /// The value of the bound, if it is a number. ShEx only has bounds that are numbers.
    pub(crate) fn number(&self) -> Option<NumericLiteral> {
        self.0.to_checked_concrete().numeric_value()
    }
}

impl From<Literal> for Bound {
    fn from(literal: Literal) -> Self {
        Bound::new(literal)
    }
}

impl From<Bound> for Literal {
    fn from(bound: Bound) -> Self {
        bound.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(lexical_form: &str) -> Bound {
        let datatype = Literal::bare_datatype(lexical_form).unwrap();
        Bound::new(Literal::new(lexical_form, datatype))
    }

    #[test]
    fn bounds_do_not_keep_the_datatype_of_a_number() {
        assert_eq!(number("5"), number("5.0"));
        assert_eq!(number("5"), number("05E0"));
        assert_eq!(number("5.50").literal().to_string(), "5.5");
        let date = Literal::new("2020-01-01", IriS::new_unchecked(XsdVocab::XSD_DATE));
        assert_eq!(*Bound::new(date.clone()).literal(), date);
        let wrong = Literal::new("five", IriS::new_unchecked(XsdVocab::XSD_INTEGER));
        assert_eq!(*Bound::new(wrong.clone()).literal(), wrong);
    }

    #[test]
    fn the_strictest_facets_are_kept() {
        let and = |a: Facet, b: Facet| a.and(&b);
        assert_eq!(and(Facet::MinLength(2), Facet::MinLength(3)), Some(Facet::MinLength(3)));
        assert_eq!(and(Facet::MaxLength(2), Facet::MaxLength(3)), Some(Facet::MaxLength(2)));
        assert_eq!(and(Facet::MinLength(2), Facet::MaxLength(3)), None);
        // As text, 10 goes before 9
        assert_eq!(
            and(Facet::MinInclusive(number("9")), Facet::MinInclusive(number("10"))),
            Some(Facet::MinInclusive(number("10")))
        );
        assert_eq!(
            and(Facet::MaxExclusive(number("9.5")), Facet::MaxExclusive(number("10"))),
            Some(Facet::MaxExclusive(number("9.5")))
        );
        let pattern = |regex| Facet::Pattern(Pattern::new(regex, "").unwrap());
        assert_eq!(and(pattern("a"), pattern("b")), None);
        assert_eq!(and(pattern("a/b"), pattern(r"a\/b")), Some(pattern("a/b")));
    }

    #[test]
    fn invalid_patterns_are_errors() {
        assert!(Pattern::new("(", "").is_err());
        assert!(Pattern::new("a", "z").is_err());
    }
}

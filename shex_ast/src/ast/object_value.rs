use prefixmap::error::DerefError;
use prefixmap::{DerefIri, IriRef};
use rudof_iri::IriS;
use rudof_iri::error::IriSError;
use rudof_rdf::rdf_core::term::{
    IriOrBlankNode, Object,
    literal::{BaseDirection, ConcreteLiteral, Lang, NumericLiteral},
};
use rust_decimal::Decimal;
use serde::de::Unexpected;
use serde::ser::SerializeMap;
use serde::{
    Deserialize, Serialize, Serializer,
    de::{self, MapAccess, Visitor},
};
use std::fmt::{self, Display};
use std::str::FromStr;

use crate::Node;
use crate::ast::{
    BYTE_STR, DATETIME_STR, FLOAT_STR, LONG_STR, NEGATIVE_INTEGER_STR, NON_NEGATIVE_INTEGER_STR,
    NON_POSITIVE_INTEGER_STR, POSITIVE_INTEGER_STR, SHORT_STR, UNSIGNED_BYTE_STR, UNSIGNED_INT_STR, UNSIGNED_LONG_STR,
    UNSIGNED_SHORT_STR,
};

use super::{BOOLEAN_STR, DECIMAL_STR, DOUBLE_STR, INTEGER_STR, TripleTermValue};

/// An object value can be either an IRI reference or a literal
/// It is used in various places in ShEx, for example in ValueSetValue, or as focus node in ShapeMap
/// It is similar to srdf::Object but does not include blank nodes
#[derive(Debug, PartialEq, Clone)]
pub enum ObjectValue {
    IriRef(IriRef),
    Literal(ConcreteLiteral),
    TripleTerm(Box<TripleTermValue>),
}

impl ObjectValue {
    pub fn integer(n: isize) -> ObjectValue {
        ObjectValue::Literal(ConcreteLiteral::integer(n as i128))
    }

    pub fn double(n: f64) -> ObjectValue {
        ObjectValue::Literal(ConcreteLiteral::double(n))
    }

    pub fn decimal(n: Decimal) -> ObjectValue {
        ObjectValue::Literal(ConcreteLiteral::decimal(n))
    }

    pub fn bool(b: bool) -> ObjectValue {
        ObjectValue::Literal(ConcreteLiteral::boolean(b))
    }

    pub fn literal(lit: ConcreteLiteral) -> ObjectValue {
        ObjectValue::Literal(lit)
    }

    pub fn datatype_literal(lexical_form: &str, datatype: &IriRef) -> ObjectValue {
        ObjectValue::Literal(ConcreteLiteral::lit_datatype(lexical_form, datatype))
    }

    /// Creates an `xsd:integer`, `xsd:decimal` or `xsd:double` literal from a ShExJ value.
    /// The lexical form is kept because ShEx value sets compare literals as RDF terms
    /// (e.g. `[0]` does not match `"00"`), in the same way as the ShExC parser does.
    ///
    /// # Errors
    ///
    /// Returns an error if the lexical form is not valid for the datatype.
    pub(crate) fn numeric_literal(lexical_form: &str, datatype: &str) -> Result<ObjectValue, String> {
        match datatype {
            INTEGER_STR => ConcreteLiteral::parse_integer(lexical_form).map(|_| ()),
            DECIMAL_STR => ConcreteLiteral::parse_decimal(lexical_form).map(|_| ()),
            DOUBLE_STR => ConcreteLiteral::parse_double(lexical_form).map(|_| ()),
            _ => Err(format!("{datatype} is not a numeric datatype")),
        }?;
        Ok(ObjectValue::datatype_literal(
            lexical_form,
            &IriRef::iri(IriS::new_unchecked(datatype)),
        ))
    }

    /// Creates a string with an optional language tag and an optional direction from a ShExJ value.
    ///
    /// # Errors
    ///
    /// Returns an error if the language tag is not valid, or if there is a direction without a language tag.
    pub(crate) fn string_literal(
        lexical_form: &str,
        language: Option<&str>,
        direction: Option<BaseDirection>,
    ) -> Result<ObjectValue, String> {
        let literal = match (language, direction) {
            (None, None) => ConcreteLiteral::str(lexical_form),
            (None, Some(direction)) => return Err(format!("Direction {direction} without a language tag")),
            (Some(language), direction) => {
                let lang = Lang::new(language).map_err(|e| format!("Invalid language tag {language}: {e}"))?;
                match direction {
                    None => ConcreteLiteral::lang_str(lexical_form, lang),
                    Some(direction) => ConcreteLiteral::dir_lang_str(lexical_form, lang, direction),
                }
            },
        };
        Ok(ObjectValue::Literal(literal))
    }

    pub fn triple_term(value: TripleTermValue) -> ObjectValue {
        ObjectValue::TripleTerm(Box::new(value))
    }

    pub fn lexical_form(&self) -> String {
        match self {
            ObjectValue::IriRef(iri) => iri.to_string(),
            ObjectValue::Literal(lit) => lit.lexical_form(),
            ObjectValue::TripleTerm(value) => value.to_string(),
        }
    }

    pub fn iri(iri: IriS) -> Self {
        ObjectValue::IriRef(IriRef::iri(iri))
    }

    pub fn iri_ref(iri: IriRef) -> Self {
        ObjectValue::IriRef(iri)
    }

    pub fn prefixed(alias: &str, local: &str) -> Self {
        ObjectValue::IriRef(IriRef::prefixed(alias, local))
    }

    pub fn str(str: &str) -> Self {
        ObjectValue::Literal(ConcreteLiteral::str(str))
    }
}

impl DerefIri for ObjectValue {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&prefixmap::PrefixMap>) -> Result<Self, DerefError> {
        match self {
            ObjectValue::IriRef(iri_ref) => {
                let new_iri_ref = iri_ref.deref_iri(base, prefixmap)?;
                Ok(ObjectValue::IriRef(new_iri_ref))
            },
            ObjectValue::Literal(lit) => {
                let new_lit = lit.deref_iri(base, prefixmap)?;
                Ok(ObjectValue::Literal(new_lit))
            },
            ObjectValue::TripleTerm(value) => Ok(ObjectValue::TripleTerm(value.deref_iri(base, prefixmap)?)),
        }
    }
}

impl FromStr for ObjectValue {
    type Err = IriSError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let iri_ref = IriRef::try_from(s)?;
        Ok(ObjectValue::IriRef(iri_ref))
    }
}

impl Serialize for ObjectValue {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            ObjectValue::Literal(ConcreteLiteral::BooleanLiteral(value)) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", BOOLEAN_STR)?;
                let value_str = if *value { "true" } else { "false" };
                map.serialize_entry("value", value_str)?;
                map.end()
            },
            ObjectValue::Literal(ConcreteLiteral::NumericLiteral(num)) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", get_type_str(num))?;
                map.serialize_entry("value", &num.to_string())?;
                map.end()
            },
            ObjectValue::Literal(ConcreteLiteral::DatetimeLiteral(date_time)) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", DATETIME_STR)?;
                map.serialize_entry("value", &date_time.to_string())?;
                map.end()
            },

            ObjectValue::IriRef(iri) => serializer.serialize_str(iri.to_string().as_str()),
            ObjectValue::TripleTerm(value) => value.serialize(serializer),
            ObjectValue::Literal(ConcreteLiteral::StringLiteral {
                lexical_form,
                lang,
                direction,
            }) => {
                let mut map = serializer.serialize_map(Some(3))?;
                if let Some(lan) = lang {
                    map.serialize_entry("language", &Some(lan))?;
                }
                if let Some(direction) = direction {
                    map.serialize_entry("direction", direction)?;
                }
                map.serialize_entry("value", lexical_form)?;
                map.end()
            },
            ObjectValue::Literal(ConcreteLiteral::DatatypeLiteral { lexical_form, datatype }) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", datatype)?;
                map.serialize_entry("value", lexical_form)?;
                map.end()
            },
            ObjectValue::Literal(ConcreteLiteral::WrongDatatypeLiteral {
                lexical_form,
                datatype,
                error,
            }) => {
                // TODO: Maybe raise some warning instead of using the error field?
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", datatype)?;
                map.serialize_entry("value", lexical_form)?;
                map.serialize_entry("error", error)?;
                map.end()
            },
        }
    }
}

fn get_type_str(n: &NumericLiteral) -> &str {
    match n {
        NumericLiteral::Integer(_) => INTEGER_STR,
        NumericLiteral::Double(_) => DOUBLE_STR,
        NumericLiteral::Decimal(_) => DECIMAL_STR,
        NumericLiteral::Long(_) => LONG_STR,
        NumericLiteral::Float(_) => FLOAT_STR,
        NumericLiteral::Byte(_) => BYTE_STR,
        NumericLiteral::Short(_) => SHORT_STR,
        NumericLiteral::NonNegativeInteger(_) => NON_NEGATIVE_INTEGER_STR,
        NumericLiteral::UnsignedLong(_) => UNSIGNED_LONG_STR,
        NumericLiteral::UnsignedInt(_) => UNSIGNED_INT_STR,
        NumericLiteral::UnsignedShort(_) => UNSIGNED_SHORT_STR,
        NumericLiteral::UnsignedByte(_) => UNSIGNED_BYTE_STR,
        NumericLiteral::PositiveInteger(_) => POSITIVE_INTEGER_STR,
        NumericLiteral::NegativeInteger(_) => NEGATIVE_INTEGER_STR,
        NumericLiteral::NonPositiveInteger(_) => NON_POSITIVE_INTEGER_STR,
    }
}

#[derive(Debug, PartialEq)]
enum ObjectValueType {
    Boolean,
    Integer,
    Decimal,
    Double,
    TripleTermValue,
    Other(IriRef),
}

impl ObjectValueType {
    fn parse(s: &str) -> Result<ObjectValueType, IriSError> {
        match s {
            BOOLEAN_STR => Ok(ObjectValueType::Boolean),
            DECIMAL_STR => Ok(ObjectValueType::Decimal),
            DOUBLE_STR => Ok(ObjectValueType::Double),
            INTEGER_STR => Ok(ObjectValueType::Integer),
            "TripleTermValue" => Ok(ObjectValueType::TripleTermValue),
            other => {
                let iri = FromStr::from_str(other)?;
                Ok(ObjectValueType::Other(iri))
            },
        }
    }
}

impl<'de> Deserialize<'de> for ObjectValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        enum Field {
            Type,
            Value,
            Language,
            LanguageTag,
            Direction,
            Subject,
            Predicate,
            Object,
        }

        impl<'de> Deserialize<'de> for Field {
            fn deserialize<D>(deserializer: D) -> Result<Field, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                struct FieldVisitor;

                impl Visitor<'_> for FieldVisitor {
                    type Value = Field;

                    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                        formatter.write_str("`value` for object value")
                    }

                    fn visit_str<E>(self, value: &str) -> Result<Field, E>
                    where
                        E: de::Error,
                    {
                        match value {
                            "type" => Ok(Field::Type),
                            "value" => Ok(Field::Value),
                            "language" => Ok(Field::Language),
                            "languageTag" => Ok(Field::LanguageTag),
                            "direction" => Ok(Field::Direction),
                            "subject" => Ok(Field::Subject),
                            "predicate" => Ok(Field::Predicate),
                            "object" => Ok(Field::Object),
                            _ => Err(de::Error::unknown_field(value, FIELDS)),
                        }
                    }
                }

                deserializer.deserialize_identifier(FieldVisitor)
            }
        }

        struct ObjectValueVisitor;

        impl<'de> Visitor<'de> for ObjectValueVisitor {
            type Value = ObjectValue;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("object value")
            }

            fn visit_map<V>(self, mut map: V) -> Result<ObjectValue, V::Error>
            where
                V: MapAccess<'de>,
            {
                let mut value: Option<String> = None;
                let mut type_: Option<ObjectValueType> = None;
                let mut language: Option<String> = None;
                let mut language_tag: Option<String> = None;
                let mut direction: Option<BaseDirection> = None;
                let mut subject: Option<IriRef> = None;
                let mut predicate: Option<IriRef> = None;
                let mut object: Option<ObjectValue> = None;

                while let Some(key) = map.next_key()? {
                    match key {
                        Field::Type => {
                            if type_.is_some() {
                                return Err(de::Error::duplicate_field("type"));
                            }
                            let value: String = map.next_value()?;

                            let parsed_type_ = ObjectValueType::parse(value.as_str()).map_err(|e| {
                                de::Error::custom(format!(
                                    "Error parsing ValueSetValue type, found: {value}. Error: {e}"
                                ))
                            })?;
                            type_ = Some(parsed_type_);
                        },
                        Field::Value => {
                            if value.is_some() {
                                return Err(de::Error::duplicate_field("value"));
                            }
                            value = Some(map.next_value()?);
                        },
                        Field::Language => {
                            if language.is_some() {
                                return Err(de::Error::duplicate_field("language"));
                            }
                            language = Some(map.next_value()?);
                        },
                        Field::LanguageTag => {
                            if language_tag.is_some() {
                                return Err(de::Error::duplicate_field("languageTag"));
                            }
                            language_tag = Some(map.next_value()?);
                        },
                        Field::Direction => {
                            if direction.is_some() {
                                return Err(de::Error::duplicate_field("direction"));
                            }
                            direction = Some(map.next_value()?);
                        },
                        Field::Subject => {
                            if subject.is_some() {
                                return Err(de::Error::duplicate_field("subject"));
                            }
                            subject = Some(map.next_value()?);
                        },
                        Field::Predicate => {
                            if predicate.is_some() {
                                return Err(de::Error::duplicate_field("predicate"));
                            }
                            predicate = Some(map.next_value()?);
                        },
                        Field::Object => {
                            if object.is_some() {
                                return Err(de::Error::duplicate_field("object"));
                            }
                            object = Some(map.next_value()?);
                        },
                    }
                }
                match type_ {
                    Some(ObjectValueType::TripleTermValue) => Ok(ObjectValue::triple_term(TripleTermValue::new(
                        subject.ok_or_else(|| de::Error::missing_field("subject"))?,
                        predicate.ok_or_else(|| de::Error::missing_field("predicate"))?,
                        object.ok_or_else(|| de::Error::missing_field("object"))?,
                    ))),
                    Some(ObjectValueType::Boolean) => match value {
                        Some(s) => match s.as_str() {
                            "false" => Ok(ObjectValue::bool(false)),
                            "true" => Ok(ObjectValue::bool(true)),
                            _ => Err(de::Error::invalid_value(Unexpected::Str(&s), &self)),
                        },
                        None => Err(de::Error::missing_field("value")),
                    },
                    Some(ObjectValueType::Decimal) => match value {
                        Some(s) => ObjectValue::numeric_literal(&s, DECIMAL_STR).map_err(de::Error::custom),
                        None => Err(de::Error::missing_field("value")),
                    },
                    Some(ObjectValueType::Double) => match value {
                        Some(s) => ObjectValue::numeric_literal(&s, DOUBLE_STR).map_err(de::Error::custom),
                        None => Err(de::Error::missing_field("value")),
                    },
                    Some(ObjectValueType::Integer) => match value {
                        Some(s) => ObjectValue::numeric_literal(&s, INTEGER_STR).map_err(de::Error::custom),
                        None => Err(de::Error::missing_field("value")),
                    },
                    Some(ObjectValueType::Other(iri)) => match value {
                        Some(v) => match language_tag {
                            Some(lang) => {
                                ObjectValue::string_literal(&v, Some(&lang), direction).map_err(de::Error::custom)
                            },
                            None => Ok(ObjectValue::datatype_literal(&v, &iri)),
                        },
                        None => Err(de::Error::missing_field("value")),
                    },
                    None => match value {
                        Some(lexical_form) => {
                            ObjectValue::string_literal(&lexical_form, language.as_deref(), direction)
                                .map_err(de::Error::custom)
                        },
                        None => Err(de::Error::missing_field("value")),
                    },
                }
            }

            fn visit_str<E>(self, s: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let iri_ref = IriRef::from_str(s)
                    .map_err(|e| de::Error::custom(format!("Cannot convert string `{s}` to Iri: {e}")))?;
                Ok(ObjectValue::IriRef(iri_ref))
            }
        }

        const FIELDS: &[&str] = &[
            "value",
            "type",
            "language",
            "languageTag",
            "direction",
            "subject",
            "predicate",
            "object",
        ];
        deserializer.deserialize_any(ObjectValueVisitor)
    }
}

impl From<&ObjectValue> for Object {
    fn from(value: &ObjectValue) -> Self {
        match value {
            ObjectValue::IriRef(iri_ref) => {
                let iri = iri_ref.get_iri().unwrap(); // Should not fail, as it was already deref'ed
                Object::from(iri.clone())
            },
            ObjectValue::Literal(literal) => literal.clone().into(),
            ObjectValue::TripleTerm(value) => {
                let iri = |iri_ref: &IriRef| iri_ref.get_iri().unwrap().clone(); // Already deref'ed, as above
                Object::Triple {
                    subject: Box::new(IriOrBlankNode::Iri(iri(&value.subject))),
                    predicate: iri(&value.predicate),
                    object: Box::new((&value.object).into()),
                }
            },
        }
    }
}

impl From<&ObjectValue> for Node {
    fn from(value: &ObjectValue) -> Self {
        let obj: Object = value.into();
        Node::from(obj)
    }
}

impl Display for ObjectValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ObjectValue::IriRef(iri_ref) => write!(f, "{iri_ref}"),
            ObjectValue::Literal(sliteral) => write!(f, "{sliteral}"),
            ObjectValue::TripleTerm(value) => write!(f, "{value}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xsd(local: &str) -> IriRef {
        IriRef::iri(IriS::new_unchecked(&format!(
            "http://www.w3.org/2001/XMLSchema#{local}"
        )))
    }

    // ShEx value sets compare literals as RDF terms, so the ShExJ value must keep
    // its lexical form (like the ShExC parser and the RDF data do).
    #[test]
    fn numeric_values_keep_lexical_form() {
        for (value, local) in [
            ("0", "integer"),
            ("00", "integer"),
            ("+1", "integer"),
            ("0.0", "decimal"),
            ("0.0e0", "double"),
            ("0.0E0", "double"),
        ] {
            let json = format!(r#"{{ "value": "{value}", "type": "http://www.w3.org/2001/XMLSchema#{local}" }}"#);
            let parsed: ObjectValue = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, ObjectValue::datatype_literal(value, &xsd(local)), "{json}");
        }
    }

    #[test]
    fn numeric_values_with_invalid_lexical_form_are_rejected() {
        for (value, local) in [("a", "integer"), ("1.5", "integer"), ("x", "decimal"), ("y", "double")] {
            let json = format!(r#"{{ "value": "{value}", "type": "http://www.w3.org/2001/XMLSchema#{local}" }}"#);
            assert!(serde_json::from_str::<ObjectValue>(&json).is_err(), "{json}");
        }
    }

    #[test]
    fn numeric_values_roundtrip_through_json() {
        let json = r#"{"value":"00","type":"http://www.w3.org/2001/XMLSchema#integer"}"#;
        let parsed: ObjectValue = serde_json::from_str(json).unwrap();
        let reparsed: ObjectValue = serde_json::from_str(&serde_json::to_string(&parsed).unwrap()).unwrap();
        assert_eq!(parsed, reparsed);
    }
}

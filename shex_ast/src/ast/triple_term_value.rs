use super::object_value::ObjectValue;
use prefixmap::error::DerefError;
use prefixmap::{DerefIri, IriRef, PrefixMap};
use rudof_iri::IriS;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use std::fmt::{self, Display};

/// A triple term with no variable parts, such as `<<( :a :p :b )>>` in a value set.
/// The parser of [`ObjectValue`] reads it.
#[derive(Debug, PartialEq, Clone)]
pub struct TripleTermValue {
    pub subject: IriRef,
    pub predicate: IriRef,
    pub object: ObjectValue,
}

impl TripleTermValue {
    pub fn new(subject: IriRef, predicate: IriRef, object: ObjectValue) -> Self {
        TripleTermValue {
            subject,
            predicate,
            object,
        }
    }
}

impl DerefIri for TripleTermValue {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, DerefError> {
        Ok(TripleTermValue {
            subject: self.subject.deref_iri(base, prefixmap)?,
            predicate: self.predicate.deref_iri(base, prefixmap)?,
            object: self.object.deref_iri(base, prefixmap)?,
        })
    }
}

impl Serialize for TripleTermValue {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("type", "TripleTermValue")?;
        map.serialize_entry("subject", &self.subject)?;
        map.serialize_entry("predicate", &self.predicate)?;
        map.serialize_entry("object", &self.object)?;
        map.end()
    }
}

impl Display for TripleTermValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<<( {} {} {} )>>", self.subject, self.predicate, self.object)
    }
}

use crate::types::MessageMap;
use prefixmap::PrefixMap;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub struct BasicSparql {
    select: String,
    message: Option<MessageMap>,
    deactivated: Option<bool>,
    prefixes: Option<PrefixMap>,
}

impl BasicSparql {
    pub fn new(select: String) -> Self {
        Self {
            select,
            message: None,
            deactivated: None,
            prefixes: None,
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: Option<MessageMap>) -> Self {
        self.message = message;
        self
    }

    #[must_use]
    pub fn with_deactivated(mut self, deactivated: Option<bool>) -> Self {
        self.deactivated = deactivated;
        self
    }

    #[must_use]
    pub fn with_prefixes(mut self, prefixes: Option<PrefixMap>) -> Self {
        self.prefixes = prefixes;
        self
    }

    pub fn select(&self) -> &String {
        &self.select
    }

    pub fn message(&self) -> Option<&MessageMap> {
        self.message.as_ref()
    }

    pub fn deactivated(&self) -> Option<bool> {
        self.deactivated
    }

    pub fn prefixes(&self) -> Option<&PrefixMap> {
        self.prefixes.as_ref()
    }
}

impl Display for BasicSparql {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Sparql: select: {}, deactivated: {:?}, message: {:?}, prefixes: {:?}",
            self.select(),
            self.deactivated(),
            self.message(),
            self.prefixes(),
        )
    }
}

/// `query` after the declarations of its prefixes.
#[cfg(feature = "sparql")]
pub(crate) fn with_prefixes(query: &str, prefixes: Option<&PrefixMap>) -> String {
    let prefixes = prefixes.into_iter().flat_map(PrefixMap::iter);
    let mut text: String = prefixes
        .map(|(prefix, iri)| format!("PREFIX {prefix}: <{iri}>\n"))
        .collect();
    text.push_str(query);
    text
}

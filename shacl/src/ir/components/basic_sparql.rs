use crate::types::{MessageMap, Severity};
use prefixmap::PrefixMap;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub struct BasicSparql {
    select: String,
    message: Option<MessageMap>,
    severity: Option<Severity>,
    deactivated: Option<bool>,
    prefixes: Option<PrefixMap>,
}

impl BasicSparql {
    pub fn new(select: String) -> Self {
        Self {
            select,
            message: None,
            severity: None,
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
    pub fn with_severity(mut self, severity: Option<Severity>) -> Self {
        self.severity = severity;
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

    /// The severity of the results. Without one, they have the severity of the shape.
    pub fn severity(&self) -> Option<&Severity> {
        self.severity.as_ref()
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
            "Sparql: select: {}, deactivated: {:?}, message: {:?}, severity: {:?}, prefixes: {:?}",
            self.select(),
            self.deactivated(),
            self.message(),
            self.severity(),
            self.prefixes(),
        )
    }
}

/// `query` after the declarations of its prefixes.
pub(crate) fn with_prefixes(query: &str, prefixes: Option<&PrefixMap>) -> String {
    let prefixes = prefixes.into_iter().flat_map(PrefixMap::iter);
    let mut text: String = prefixes
        .map(|(prefix, iri)| format!("PREFIX {prefix}: <{iri}>\n"))
        .collect();
    text.push_str(query);
    text
}

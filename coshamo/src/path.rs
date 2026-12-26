use rudof_iri::IriS;
use rudof_iri::error::IriSError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// The triples of a focus node that a [`Property`](crate::Property) is about.
///
/// Its text is an IRI, with `^` before it if it is an inverse path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Path {
    /// The triples with the focus node as the subject. The values are the objects.
    Predicate(IriS),
    /// The triples with the focus node as the object. The values are the subjects.
    Inverse(IriS),
}

impl Path {
    pub fn predicate(&self) -> &IriS {
        match self {
            Path::Predicate(predicate) | Path::Inverse(predicate) => predicate,
        }
    }

    pub fn is_inverse(&self) -> bool {
        matches!(self, Path::Inverse(_))
    }
}

impl From<IriS> for Path {
    fn from(predicate: IriS) -> Self {
        Path::Predicate(predicate)
    }
}

impl Display for Path {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let inverse = if self.is_inverse() { "^" } else { "" };
        write!(f, "{inverse}{}", self.predicate())
    }
}

impl From<Path> for String {
    fn from(path: Path) -> Self {
        path.to_string()
    }
}

impl TryFrom<String> for Path {
    type Error = IriSError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        match s.strip_prefix('^') {
            Some(iri) => Ok(Path::Inverse(IriS::from_str(iri)?)),
            None => Ok(Path::Predicate(IriS::from_str(&s)?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip() {
        for text in ["http://e.org/p", "^http://e.org/p"] {
            let path = Path::try_from(text.to_owned()).unwrap();
            assert_eq!(path.is_inverse(), text.starts_with('^'));
            assert_eq!(String::from(path), text);
        }
    }
}

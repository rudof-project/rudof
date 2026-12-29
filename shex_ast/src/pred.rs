use prefixmap::PrefixMap;
use rbe::Key;
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::hash::{Hash, Hasher};

/// The predicate of a triple constraint, or of a triple of the neighbourhood of a node, with its
/// direction and its assertion mark.
///
/// The wildcard `NONASSERTED .` is a predicate too. The non-asserted triples that it selects have
/// the wildcard mark, and keep their own IRI. So all the wildcard predicates are equal: the IRI
/// only tells which triple it is.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Pred {
    iri: IriS,
    is_direct: bool,
    mark: Mark,
}

/// Which triples a predicate is about.
#[derive(PartialEq, Eq, Hash, Debug, Default, Clone, Copy, Serialize, Deserialize)]
enum Mark {
    #[default]
    Asserted,
    NonAsserted,
    /// The non-asserted triples that no other triple constraint mentions
    Wildcard,
}

impl Pred {
    pub fn new(iri: IriS, is_direct: bool) -> Self {
        Pred {
            iri,
            is_direct,
            mark: Mark::Asserted,
        }
    }

    pub fn new_unchecked(str: &str) -> Self {
        Pred::new(IriS::new_unchecked(str), true)
    }

    /// The predicate of a triple that is not in the graph, but that has a reifier.
    pub fn non_asserted(iri: IriS, is_direct: bool) -> Self {
        Pred {
            iri,
            is_direct,
            mark: Mark::NonAsserted,
        }
    }

    /// The predicate of `NONASSERTED .`
    pub fn wildcard() -> Self {
        Pred {
            iri: IriS::default(),
            is_direct: true,
            mark: Mark::Wildcard,
        }
    }

    /// The same predicate, selected by `NONASSERTED .`
    #[must_use]
    pub fn as_wildcard(&self) -> Self {
        Pred {
            mark: Mark::Wildcard,
            ..self.clone()
        }
    }

    pub fn iri(&self) -> &IriS {
        &self.iri
    }

    pub fn is_direct(&self) -> bool {
        self.is_direct
    }

    /// Whether it is about the non-asserted triples: `NONASSERTED p` or `NONASSERTED .`
    pub fn is_non_asserted(&self) -> bool {
        self.mark != Mark::Asserted
    }

    pub fn is_wildcard(&self) -> bool {
        self.mark == Mark::Wildcard
    }

    /// The property as an error names it: without the direction, and with the mark if it is
    /// `NONASSERTED`.
    pub fn show_property(&self, prefixmap: &PrefixMap) -> String {
        Pred {
            is_direct: true,
            ..self.clone()
        }
        .show_qualified(prefixmap)
    }

    pub fn show_qualified(&self, prefixmap: &PrefixMap) -> String {
        self.show(prefixmap.qualify(&self.iri))
    }

    fn show(&self, iri: String) -> String {
        let iri = if self.is_wildcard() && self.iri == IriS::default() {
            ".".to_owned()
        } else {
            iri
        };
        let mark = if self.is_non_asserted() { "NONASSERTED " } else { "" };
        let inverse = if self.is_direct { "" } else { "^" };
        format!("{mark}{inverse}{iri}")
    }
}

impl PartialEq for Pred {
    fn eq(&self, other: &Self) -> bool {
        self.mark == other.mark && (self.is_wildcard() || (self.is_direct == other.is_direct && self.iri == other.iri))
    }
}

impl Eq for Pred {}

impl Hash for Pred {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.mark.hash(state);
        if !self.is_wildcard() {
            self.iri.hash(state);
            self.is_direct.hash(state);
        }
    }
}

impl Display for Pred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.show(self.iri.to_string()))
    }
}

impl From<IriS> for Pred {
    fn from(iri: IriS) -> Self {
        Pred::new(iri, true)
    }
}

impl Key for Pred {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_and_the_direction_are_part_of_a_predicate() {
        let p = IriS::new_unchecked("http://example.org/p");
        let asserted = Pred::new(p.clone(), true);
        let non_asserted = Pred::non_asserted(p.clone(), true);
        assert_ne!(asserted, non_asserted);
        assert_ne!(non_asserted, Pred::non_asserted(p, false));
        assert_ne!(non_asserted, non_asserted.as_wildcard());
    }

    #[test]
    fn the_wildcard_is_equal_to_the_triples_that_it_selects() {
        let p = Pred::non_asserted(IriS::new_unchecked("http://example.org/p"), true).as_wildcard();
        assert_eq!(p, Pred::wildcard());
        assert_eq!(p.to_string(), "NONASSERTED http://example.org/p");
        assert_eq!(Pred::wildcard().to_string(), "NONASSERTED .");
    }
}

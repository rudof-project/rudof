use crate::OrderedSet;
use rudof_iri::IriS;
use rudof_iri::error::IriSError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// The way from a focus node to the values of a [`Property`](crate::Property).
///
/// It is a predicate, its inverse, or a property path, as in SPARQL and SHACL. The functions of this
/// type simplify the paths, so that only predicates have an inverse. For example, `^(p/q)` is
/// `^q/^p`. The values are a set: two ways to the same value count as one.
///
/// Its text has the syntax of SPARQL. If the path is only an IRI or `^` and an IRI, the IRI has no
/// angle brackets.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Path {
    /// The triples with the focus node as the subject. The values are the objects.
    Predicate(IriS),
    /// The triples with the focus node as the object. The values are the subjects.
    Inverse(IriS),
    /// `p/q`: one path after another. [`Path::sequence`] builds it.
    Sequence(Vec<Path>),
    /// `p|q`: the values of any of the paths. [`Path::alternative`] builds it.
    Alternative(OrderedSet<Path>),
    /// `p*`. [`Path::zero_or_more`] builds it.
    ZeroOrMore(Box<Path>),
    /// `p+`. [`Path::one_or_more`] builds it.
    OneOrMore(Box<Path>),
    /// `p?`. [`Path::zero_or_one`] builds it.
    ZeroOrOne(Box<Path>),
    /// Triples that are not in the graph. It is not a part of other paths.
    NonAsserted(NonAsserted),
}

/// The non-asserted triples of a focus node: the ones that have a reifier, but that are not in the
/// graph. The other paths only see the triples of the graph.
///
/// Its text is `nonAsserted` and the predicate, its inverse, or a negated property set of SPARQL.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NonAsserted {
    /// The triples with the focus node as the subject. The values are the objects.
    Predicate(IriS),
    /// The triples with the focus node as the object. The values are the subjects.
    Inverse(IriS),
    /// `!(p|q)`: the triples with the focus node as the subject and any other predicate. `!()` is
    /// any predicate. In contrast with `NONASSERTED .` of ShEx, it does not depend on the shape.
    Except(OrderedSet<IriS>),
}

impl NonAsserted {
    /// The first word of its text.
    pub(crate) const KEYWORD: &str = "nonAsserted";
}

impl Path {
    /// `p/q/...` in its simplest form. It needs at least one path.
    pub fn sequence(paths: impl IntoIterator<Item = Path>) -> Self {
        let mut members = Vec::new();
        for path in paths {
            match path {
                Path::Sequence(paths) => members.extend(paths),
                other => members.push(other),
            }
        }
        if members.len() == 1 {
            members.remove(0)
        } else {
            Path::Sequence(members)
        }
    }

    /// `p|q|...` in its simplest form. It needs at least one path.
    pub fn alternative(paths: impl IntoIterator<Item = Path>) -> Self {
        let mut members = OrderedSet::new();
        for path in paths {
            match path {
                Path::Alternative(paths) => members.extend(paths),
                other => _ = members.insert(other),
            }
        }
        match members.first() {
            Some(path) if members.len() == 1 => path.clone(),
            _ => Path::Alternative(members),
        }
    }

    /// `^p` in its simplest form. [`NonAsserted::Except`] has no inverse, so it does not change.
    #[must_use]
    pub fn inverse(self) -> Self {
        match self {
            Path::Predicate(predicate) => Path::Inverse(predicate),
            Path::Inverse(predicate) => Path::Predicate(predicate),
            Path::Sequence(paths) => Path::Sequence(paths.into_iter().rev().map(Path::inverse).collect()),
            Path::Alternative(paths) => Path::Alternative(paths.into_iter().map(Path::inverse).collect()),
            Path::ZeroOrMore(path) => Path::ZeroOrMore(Box::new(path.inverse())),
            Path::OneOrMore(path) => Path::OneOrMore(Box::new(path.inverse())),
            Path::ZeroOrOne(path) => Path::ZeroOrOne(Box::new(path.inverse())),
            Path::NonAsserted(NonAsserted::Predicate(predicate)) => Path::NonAsserted(NonAsserted::Inverse(predicate)),
            Path::NonAsserted(NonAsserted::Inverse(predicate)) => Path::NonAsserted(NonAsserted::Predicate(predicate)),
            path @ Path::NonAsserted(NonAsserted::Except(_)) => path,
        }
    }

    /// True if a triple can match both paths. A property path is only compared with an equal one.
    pub(crate) fn overlaps(&self, other: &Path) -> bool {
        match (self, other) {
            (Path::NonAsserted(NonAsserted::Except(_)), Path::NonAsserted(NonAsserted::Except(_))) => true,
            (Path::NonAsserted(NonAsserted::Predicate(p)), Path::NonAsserted(NonAsserted::Except(except)))
            | (Path::NonAsserted(NonAsserted::Except(except)), Path::NonAsserted(NonAsserted::Predicate(p))) => {
                !except.contains(p)
            },
            _ => self == other,
        }
    }

    /// `p*` in its simplest form.
    #[must_use]
    pub fn zero_or_more(self) -> Self {
        match self {
            Path::ZeroOrMore(path) | Path::OneOrMore(path) | Path::ZeroOrOne(path) => Path::ZeroOrMore(path),
            path => Path::ZeroOrMore(Box::new(path)),
        }
    }

    /// `p+` in its simplest form.
    #[must_use]
    pub fn one_or_more(self) -> Self {
        match self {
            Path::ZeroOrMore(path) | Path::ZeroOrOne(path) => Path::ZeroOrMore(path),
            Path::OneOrMore(path) => Path::OneOrMore(path),
            path => Path::OneOrMore(Box::new(path)),
        }
    }

    /// `p?` in its simplest form.
    #[must_use]
    pub fn zero_or_one(self) -> Self {
        match self {
            Path::ZeroOrMore(path) | Path::OneOrMore(path) => Path::ZeroOrMore(path),
            Path::ZeroOrOne(path) => Path::ZeroOrOne(path),
            path => Path::ZeroOrOne(Box::new(path)),
        }
    }

    /// The predicate, if the path is a predicate or its inverse. These are the paths of ShEx.
    pub fn predicate(&self) -> Option<&IriS> {
        match self {
            Path::Predicate(predicate) | Path::Inverse(predicate) => Some(predicate),
            _ => None,
        }
    }

    /// True if the path is only a predicate.
    pub fn is_predicate(&self) -> bool {
        matches!(self, Path::Predicate(_))
    }

    /// True if the path is the inverse of a predicate.
    pub fn is_inverse(&self) -> bool {
        matches!(self, Path::Inverse(_))
    }

    /// True if ShEx has `EXTRA` for the path: the predicates, asserted or not.
    pub(crate) fn can_be_extra(&self) -> bool {
        matches!(self, Path::Predicate(_) | Path::NonAsserted(NonAsserted::Predicate(_)))
    }

    /// Writes the path with the syntax of SPARQL. `iri` writes the predicates.
    pub fn to_sparql(&self, iri: &dyn Fn(&IriS) -> String) -> String {
        // `|` has the lowest precedence, then `/`, and then the others
        let member = |path: &Path| match path {
            Path::Alternative(_) => format!("({})", path.to_sparql(iri)),
            _ => path.to_sparql(iri),
        };
        let repeated = |path: &Path| match path {
            Path::Predicate(_) => path.to_sparql(iri),
            _ => format!("({})", path.to_sparql(iri)),
        };
        match self {
            Path::Predicate(predicate) => iri(predicate),
            Path::Inverse(predicate) => format!("^{}", iri(predicate)),
            Path::Sequence(paths) => paths.iter().map(member).collect::<Vec<_>>().join("/"),
            Path::Alternative(paths) => {
                let paths = paths.iter().map(|path| path.to_sparql(iri));
                paths.collect::<Vec<_>>().join("|")
            },
            Path::ZeroOrMore(path) => format!("{}*", repeated(path)),
            Path::OneOrMore(path) => format!("{}+", repeated(path)),
            Path::ZeroOrOne(path) => format!("{}?", repeated(path)),
            Path::NonAsserted(path) => {
                let path = match path {
                    NonAsserted::Predicate(predicate) => iri(predicate),
                    NonAsserted::Inverse(predicate) => format!("^{}", iri(predicate)),
                    NonAsserted::Except(others) => {
                        let others: Vec<_> = others.iter().map(iri).collect();
                        format!("!({})", others.join("|"))
                    },
                };
                format!("{} {path}", NonAsserted::KEYWORD)
            },
        }
    }

    /// Reads a path with the syntax of SPARQL. `iri` reads the predicates, such as `ex:p` and
    /// `<http://example.org/p>`.
    pub(crate) fn from_sparql<E: From<PathSyntaxError>>(
        source: &str,
        iri: &dyn Fn(&str) -> Result<IriS, E>,
    ) -> Result<Self, E> {
        let non_asserted = after_keyword(source);
        let mut parser = PathParser {
            rest: non_asserted.unwrap_or(source),
            iri,
        };
        let path = match non_asserted {
            Some(_) => Path::NonAsserted(parser.non_asserted()?),
            None => parser.alternative()?,
        };
        if parser.rest.is_empty() {
            Ok(path)
        } else {
            Err(parser.error())
        }
    }
}

/// The text after `nonAsserted `, if it starts with it.
fn after_keyword(source: &str) -> Option<&str> {
    let rest = source.strip_prefix(NonAsserted::KEYWORD)?;
    rest.starts_with(char::is_whitespace).then(|| rest.trim_start())
}

/// The text that is not a path.
#[derive(Debug)]
pub(crate) struct PathSyntaxError(pub(crate) String);

struct PathParser<'a, E> {
    rest: &'a str,
    iri: &'a dyn Fn(&str) -> Result<IriS, E>,
}

impl<E: From<PathSyntaxError>> PathParser<'_, E> {
    fn error(&self) -> E {
        PathSyntaxError(self.rest.to_owned()).into()
    }

    fn accept(&mut self, operator: char) -> bool {
        let rest = self.rest.trim_start().strip_prefix(operator);
        self.rest = rest.unwrap_or(self.rest).trim_start();
        rest.is_some()
    }

    /// The text after `nonAsserted`.
    fn non_asserted(&mut self) -> Result<NonAsserted, E> {
        if self.accept('!') {
            if !self.accept('(') {
                return Err(self.error());
            }
            let mut others = OrderedSet::new();
            while !self.accept(')') {
                if !others.is_empty() && !self.accept('|') {
                    return Err(self.error());
                }
                others.insert(self.predicate()?);
            }
            return Ok(NonAsserted::Except(others));
        }
        Ok(if self.accept('^') {
            NonAsserted::Inverse(self.predicate()?)
        } else {
            NonAsserted::Predicate(self.predicate()?)
        })
    }

    fn alternative(&mut self) -> Result<Path, E> {
        let mut paths = vec![self.sequence()?];
        while self.accept('|') {
            paths.push(self.sequence()?);
        }
        Ok(Path::alternative(paths))
    }

    fn sequence(&mut self) -> Result<Path, E> {
        let mut paths = vec![self.element()?];
        while self.accept('/') {
            paths.push(self.element()?);
        }
        Ok(Path::sequence(paths))
    }

    fn predicate(&mut self) -> Result<IriS, E> {
        let end = if self.rest.starts_with('<') {
            self.rest.find('>').map(|end| end + 1)
        } else {
            self.rest.find(|c: char| c.is_whitespace() || "/|*+?()^".contains(c))
        };
        let (predicate, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        if predicate.is_empty() {
            return Err(self.error());
        }
        self.rest = rest.trim_start();
        (self.iri)(predicate)
    }

    fn element(&mut self) -> Result<Path, E> {
        if self.accept('^') {
            return Ok(self.element()?.inverse());
        }
        let mut path = if self.accept('(') {
            let path = self.alternative()?;
            if !self.accept(')') {
                return Err(self.error());
            }
            path
        } else {
            Path::Predicate(self.predicate()?)
        };
        loop {
            path = if self.accept('*') {
                path.zero_or_more()
            } else if self.accept('+') {
                path.one_or_more()
            } else if self.accept('?') {
                path.zero_or_one()
            } else {
                return Ok(path);
            };
        }
    }
}

impl From<IriS> for Path {
    fn from(predicate: IriS) -> Self {
        Path::Predicate(predicate)
    }
}

impl Display for Path {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.predicate() {
            Some(_) => f.write_str(&self.to_sparql(&ToString::to_string)),
            None => f.write_str(&self.to_sparql(&|iri| format!("<{iri}>"))),
        }
    }
}

impl From<Path> for String {
    fn from(path: Path) -> Self {
        path.to_string()
    }
}

/// Why a text is not a [`Path`].
#[derive(Debug, thiserror::Error)]
pub enum PathError {
    #[error(transparent)]
    Iri(#[from] IriSError),

    #[error("Expected a property path, found '{found}'")]
    Syntax { found: String },
}

impl From<PathSyntaxError> for PathError {
    fn from(PathSyntaxError(found): PathSyntaxError) -> Self {
        PathError::Syntax { found }
    }
}

impl TryFrom<String> for Path {
    type Error = PathError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        if !s.contains('<') && after_keyword(&s).is_none() {
            return Ok(match s.strip_prefix('^') {
                Some(iri) => Path::Inverse(IriS::from_str(iri)?),
                None => Path::Predicate(IriS::from_str(&s)?),
            });
        }
        Path::from_sparql(&s, &|predicate| {
            let iri = predicate.strip_prefix('<').and_then(|iri| iri.strip_suffix('>'));
            let iri = iri.ok_or_else(|| PathSyntaxError(predicate.to_owned()))?;
            Ok(IriS::from_str(iri)?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a path whose predicates are `p`, `q`...
    fn path(text: &str) -> Result<Path, PathError> {
        Path::from_sparql(text, &|name| Ok(IriS::new_unchecked(&format!("http://e.org/{name}"))))
    }

    fn write(path: &Path) -> String {
        path.to_sparql(&|iri| iri.as_str().replace("http://e.org/", ""))
    }

    #[test]
    fn text_round_trip() {
        for text in [
            "http://e.org/p",
            "^http://e.org/p",
            "<http://e.org/p>/^<http://e.org/q>",
            "(<http://e.org/p>|<http://e.org/q>/<http://e.org/r>)*",
        ] {
            let path = Path::try_from(text.to_owned()).unwrap();
            assert_eq!(path.is_inverse(), text.starts_with('^'));
            assert_eq!(String::from(path), text);
        }
    }

    #[test]
    fn paths_have_a_simplest_form() {
        for (text, expected) in [
            ("p", "p"),
            ("^p", "^p"),
            ("^ ^p", "p"),
            ("p / (q / r)", "p/q/r"),
            ("q|p|(p|r)", "q|p|r"),
            ("p|p", "p"),
            ("(p|q)/r", "(p|q)/r"),
            ("p|q/r", "p|q/r"),
            ("^(p/q)", "^q/^p"),
            ("^(p|q*)", "^p|(^q)*"),
            ("^p*", "(^p)*"),
            ("(p/q)+", "(p/q)+"),
            ("p*?", "p*"),
            ("(p?)+", "p*"),
            ("(p+)+", "p+"),
            ("p+?", "p*"),
        ] {
            let path = path(text).unwrap();
            assert_eq!(write(&path), expected, "{text}");
            assert_eq!(super::tests::path(&write(&path)).unwrap(), path);
        }
    }

    #[test]
    fn the_paths_of_non_asserted_triples_can_overlap() {
        let overlap = |a: &str, b: &str| path(a).unwrap().overlaps(&path(b).unwrap());
        assert!(overlap("nonAsserted ex:p", "nonAsserted !(ex:q)"));
        assert!(overlap("nonAsserted !(ex:p)", "nonAsserted !(ex:q)"));
        assert!(!overlap("nonAsserted !(ex:p)", "nonAsserted ex:p"));
        assert!(!overlap("nonAsserted !()", "nonAsserted ^ex:p"));
        assert!(!overlap("nonAsserted ex:p", "ex:p"));
    }

    #[test]
    fn wrong_paths_are_errors() {
        for text in ["", "p/", "p|", "(p", "p)", "p q", "*", "p//q"] {
            assert!(path(text).is_err(), "{text}");
        }
    }
}

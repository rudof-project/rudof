//! The RDF conversion algorithm of <https://w3c.github.io/microdata-rdf/#rdf-conversion-algorithm>.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use oxiri::{Iri, IriRef};
use oxrdf::vocab::{rdf, xsd};
use oxrdf::{BlankNode, Literal, NamedNode, NamedOrBlankNode, Term, Triple};
use regex::Regex;
use scraper::{ElementRef, Html};

use crate::{MicrodataError, Registry};

/// The elements of the document, indexed in tree order.
struct Element<'a> {
    element: ElementRef<'a>,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// The value of a property, before it becomes an RDF term.
enum PropertyValue {
    Item(usize),
    Term(Term),
}

pub(crate) struct Extractor<'a> {
    elements: Vec<Element<'a>>,
    ids: HashMap<&'a str, usize>,
    base: &'a Iri<String>,
    registry: &'a Registry,
    /// The subjects of the items that are generated or being generated.
    memory: HashMap<usize, NamedOrBlankNode>,
    /// The items whose triples are being generated, to detect an item that is its own value.
    in_progress: HashSet<usize>,
    triples: Vec<Triple>,
}

impl<'a> Extractor<'a> {
    pub(crate) fn new(document: &'a Html, base: &'a Iri<String>, registry: &'a Registry) -> Self {
        let mut extractor = Extractor {
            elements: Vec::new(),
            ids: HashMap::new(),
            base,
            registry,
            memory: HashMap::new(),
            in_progress: HashSet::new(),
            triples: Vec::new(),
        };
        extractor.index(document.root_element(), None);
        extractor
    }

    /// Adds `element` and its descendants in tree order (pre-order).
    fn index(&mut self, element: ElementRef<'a>, parent: Option<usize>) -> usize {
        let index = self.elements.len();
        self.elements.push(Element {
            element,
            parent,
            children: Vec::new(),
        });
        if let Some(id) = element.attr("id") {
            self.ids.entry(id).or_insert(index);
        }
        let children: Vec<usize> = element
            .children()
            .filter_map(ElementRef::wrap)
            .map(|child| self.index(child, Some(index)))
            .collect();
        self.elements[index].children = children;
        index
    }

    pub(crate) fn extract(mut self) -> Result<Vec<Triple>, MicrodataError> {
        let top_level_items: Vec<usize> = (0..self.elements.len())
            .filter(|&i| {
                self.has_attr(i, "itemscope") && !self.has_attr(i, "itemprop") && !self.has_attr(i, "itemprop-reverse")
            })
            .collect();
        for item in top_level_items {
            self.generate_triples(item, None)?;
        }
        Ok(self.triples)
    }

    fn attr(&self, index: usize, name: &str) -> Option<&'a str> {
        self.elements[index].element.attr(name)
    }

    fn has_attr(&self, index: usize, name: &str) -> bool {
        self.attr(index, name).is_some()
    }

    fn tokens(&self, index: usize, name: &str) -> Vec<&'a str> {
        let mut tokens: Vec<&str> = Vec::new();
        for token in self.attr(index, name).unwrap_or_default().split_ascii_whitespace() {
            if !tokens.contains(&token) {
                tokens.push(token);
            }
        }
        tokens
    }

    /// Generates the triples of an item and returns its subject.
    fn generate_triples(
        &mut self,
        item: usize,
        current_vocabulary: Option<&str>,
    ) -> Result<NamedOrBlankNode, MicrodataError> {
        if self.in_progress.contains(&item) {
            return Err(MicrodataError::ItemRecursion {
                path: self.describe(item),
            });
        }
        if let Some(subject) = self.memory.get(&item) {
            return Ok(subject.clone());
        }
        let subject: NamedOrBlankNode = match self.attr(item, "itemid").and_then(|id| self.resolve(id)) {
            Some(iri) => iri.into(),
            None => BlankNode::default().into(),
        };
        self.memory.insert(item, subject.clone());
        self.in_progress.insert(item);

        // Item types are the absolute URLs of itemtype.
        let types: Vec<NamedNode> = self
            .tokens(item, "itemtype")
            .into_iter()
            .filter_map(absolute_iri)
            .collect();
        for item_type in &types {
            self.emit(subject.clone(), rdf::TYPE.into_owned(), item_type.clone().into());
        }

        let vocabulary = match types.first() {
            Some(first) => Some(self.vocabulary_of(first.as_str())),
            None => current_vocabulary.map(str::to_string),
        };
        let vocabulary = vocabulary.as_deref();

        let (properties, reverse_properties) = self.crawl_properties(item);

        for element in properties {
            let names = self.property_names(element, "itemprop", vocabulary);
            if names.is_empty() {
                continue;
            }
            let value = self.property_value(element, vocabulary)?;
            for (predicate, name) in names {
                self.emit(subject.clone(), predicate.clone(), value.clone());
                self.expand(vocabulary, &name, &predicate, |p| {
                    Triple::new(subject.clone(), p, value.clone())
                });
            }
        }

        for element in reverse_properties {
            let names = self.property_names(element, "itemprop-reverse", vocabulary);
            if names.is_empty() {
                continue;
            }
            // A literal cannot be the subject of a reverse property, so it is ignored.
            let value: NamedOrBlankNode = match self.property_value(element, vocabulary)? {
                Term::NamedNode(n) => n.into(),
                Term::BlankNode(b) => b.into(),
                _ => continue,
            };
            for (predicate, name) in names {
                self.emit(value.clone(), predicate.clone(), subject.clone().into());
                self.expand(vocabulary, &name, &predicate, |p| {
                    Triple::new(value.clone(), p, subject.clone())
                });
            }
        }

        self.in_progress.remove(&item);
        Ok(subject)
    }

    fn emit(&mut self, subject: NamedOrBlankNode, predicate: NamedNode, object: Term) {
        self.triples.push(Triple::new(subject, predicate, object));
    }

    /// Vocabulary expansion: the subPropertyOf and equivalentProperty rules of the registry.
    fn expand(
        &mut self,
        vocabulary: Option<&str>,
        name: &str,
        predicate: &NamedNode,
        triple: impl Fn(NamedNode) -> Triple,
    ) {
        let Some(vocabulary) = vocabulary else {
            return;
        };
        // An absolute URL token is a name of the vocabulary when it starts with its prefix.
        let local_name = predicate
            .as_str()
            .strip_prefix(vocabulary)
            .map(|rest| rest.trim_start_matches('#'))
            .unwrap_or(name);
        for target in self.registry.expansions(vocabulary, local_name) {
            if let Ok(target) = NamedNode::new(target) {
                self.triples.push(triple(target));
            }
        }
    }

    /// The vocabulary URI prefix of an item type: the longest matching registry prefix, or
    /// the item type without its fragment or last path segment.
    fn vocabulary_of(&self, item_type: &str) -> String {
        if let Some(prefix) = self.registry.matching_prefix(item_type) {
            return prefix.to_string();
        }
        if let Some(hash) = item_type.find('#') {
            return item_type[..=hash].to_string();
        }
        match item_type.rfind('/') {
            Some(slash) => item_type[..=slash].to_string(),
            None => item_type.to_string(),
        }
    }

    /// The property names of an element as absolute URLs, with the token each comes from.
    fn property_names(&self, element: usize, attribute: &str, vocabulary: Option<&str>) -> Vec<(NamedNode, String)> {
        let mut names: Vec<(NamedNode, String)> = Vec::new();
        for token in self.tokens(element, attribute) {
            let iri = match absolute_iri(token) {
                Some(iri) => Some(iri),
                None => match vocabulary {
                    Some(vocabulary) if vocabulary.ends_with(['/', '#']) => {
                        NamedNode::new(format!("{vocabulary}{token}")).ok()
                    },
                    Some(vocabulary) => NamedNode::new(format!("{vocabulary}#{token}")).ok(),
                    // Untyped items have document-relative property URIs, as the test suite expects.
                    None => self.resolve(&format!("#{token}")),
                },
            };
            if let Some(iri) = iri
                && !names.iter().any(|(n, _)| n == &iri)
            {
                names.push((iri, token.to_string()));
            }
        }
        names
    }

    /// The elements with `itemprop` and with `itemprop-reverse` that are properties of `item`,
    /// following the "properties of an item" algorithm of HTML.
    fn crawl_properties(&self, item: usize) -> (Vec<usize>, Vec<usize>) {
        let mut memory: HashSet<usize> = HashSet::from([item]);
        let mut pending: Vec<usize> = self.elements[item].children.clone();
        for id in self.tokens(item, "itemref") {
            if let Some(&referenced) = self.ids.get(id) {
                pending.push(referenced);
            }
        }
        let mut found: Vec<usize> = Vec::new();
        while let Some(candidate) = pending.pop() {
            if !memory.insert(candidate) {
                continue;
            }
            if !self.has_attr(candidate, "itemscope") {
                pending.extend(self.elements[candidate].children.iter().copied());
            }
            found.push(candidate);
        }
        found.sort_unstable();
        let with = |attribute: &str| -> Vec<usize> {
            found
                .iter()
                .copied()
                .filter(|&e| !self.tokens(e, attribute).is_empty())
                .collect()
        };
        (with("itemprop"), with("itemprop-reverse"))
    }

    /// The property value of an element as an RDF term.
    fn property_value(&mut self, element: usize, vocabulary: Option<&str>) -> Result<Term, MicrodataError> {
        match self.raw_value(element) {
            PropertyValue::Item(item) => Ok(self.generate_triples(item, vocabulary)?.into()),
            PropertyValue::Term(term) => Ok(term),
        }
    }

    fn raw_value(&self, index: usize) -> PropertyValue {
        if self.has_attr(index, "itemscope") {
            return PropertyValue::Item(index);
        }
        if let Some(content) = self.attr(index, "content") {
            return PropertyValue::Term(self.language_literal(index, content).into());
        }
        let element = self.elements[index].element;
        let url_attribute = match element.value().name() {
            "audio" | "embed" | "iframe" | "img" | "source" | "track" | "video" => Some("src"),
            "a" | "area" | "link" => Some("href"),
            "object" => Some("data"),
            _ => None,
        };
        if let Some(attribute) = url_attribute {
            let url = self.attr(index, attribute).and_then(|url| self.resolve(url));
            return PropertyValue::Term(match url {
                Some(iri) => iri.into(),
                None => Literal::new_simple_literal("").into(),
            });
        }
        let literal = match element.value().name() {
            "data" | "meter" => numeric_literal(self.attr(index, "value").unwrap_or_default()),
            "time" => {
                let value = match self.attr(index, "datetime") {
                    Some(datetime) => datetime.to_string(),
                    None => element.text().collect(),
                };
                temporal_literal(&value).unwrap_or_else(|| self.language_literal(index, &value))
            },
            _ => self.language_literal(index, &element.text().collect::<String>()),
        };
        PropertyValue::Term(literal.into())
    }

    /// A literal with the language of the element, if it has one.
    fn language_literal(&self, index: usize, value: &str) -> Literal {
        match self.language(index) {
            Some(language) => Literal::new_language_tagged_literal(value, language)
                .unwrap_or_else(|_| Literal::new_simple_literal(value)),
            None => Literal::new_simple_literal(value),
        }
    }

    /// The language of an element: the nearest `xml:lang` or `lang` attribute.
    fn language(&self, index: usize) -> Option<&'a str> {
        let mut current = Some(index);
        while let Some(i) = current {
            if let Some(language) = self.attr(i, "xml:lang").or_else(|| self.attr(i, "lang")) {
                return (!language.is_empty()).then_some(language);
            }
            current = self.elements[i].parent;
        }
        None
    }

    fn resolve(&self, url: &str) -> Option<NamedNode> {
        let reference = IriRef::parse(url.trim()).ok()?;
        let iri = self.base.resolve(&reference).ok()?;
        Some(NamedNode::new_unchecked(iri.into_inner()))
    }

    /// A short description of an element for error messages.
    fn describe(&self, index: usize) -> String {
        let element = self.elements[index].element.value();
        let mut path = vec![element.name().to_string()];
        let mut current = self.elements[index].parent;
        while let Some(i) = current {
            path.push(self.elements[i].element.value().name().to_string());
            current = self.elements[i].parent;
        }
        path.reverse();
        path.join(" > ")
    }
}

fn absolute_iri(value: &str) -> Option<NamedNode> {
    Iri::parse(value)
        .ok()
        .map(|iri| NamedNode::new_unchecked(iri.into_inner()))
}

const TIMEZONE: &str = r"(Z|[+-]\d{2}:\d{2})?";

fn anchored(pattern: &str) -> Regex {
    Regex::new(&format!("^(?:{pattern})$")).expect("valid regular expression")
}

static INTEGER: LazyLock<Regex> = LazyLock::new(|| anchored(r"[+-]?\d+"));
static DOUBLE: LazyLock<Regex> = LazyLock::new(|| anchored(r"[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?|[+-]?INF|NaN"));
static DATE: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"-?\d{{4,}}-\d{{2}}-\d{{2}}{TIMEZONE}")));
static TIME: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"\d{{2}}:\d{{2}}:\d{{2}}(\.\d+)?{TIMEZONE}")));
static DATE_TIME: LazyLock<Regex> = LazyLock::new(|| {
    anchored(&format!(
        r"-?\d{{4,}}-\d{{2}}-\d{{2}}T\d{{2}}:\d{{2}}:\d{{2}}(\.\d+)?{TIMEZONE}"
    ))
});
static G_YEAR_MONTH: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"-?\d{{4,}}-\d{{2}}{TIMEZONE}")));
static G_YEAR: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"-?\d{{4,}}{TIMEZONE}")));
static DURATION: LazyLock<Regex> =
    LazyLock::new(|| anchored(r"-?P(\d+Y)?(\d+M)?(\d+D)?(T(\d+H)?(\d+M)?(\d+(\.\d+)?S)?)?"));

/// The value of a `data` or `meter` element, typed as xsd:integer or xsd:double if it can be.
fn numeric_literal(value: &str) -> Literal {
    if INTEGER.is_match(value) {
        Literal::new_typed_literal(value, xsd::INTEGER)
    } else if DOUBLE.is_match(value) {
        Literal::new_typed_literal(value, xsd::DOUBLE)
    } else {
        Literal::new_simple_literal(value)
    }
}

/// The value of a `time` element, if it has the lexical form of an XSD date or time type.
fn temporal_literal(value: &str) -> Option<Literal> {
    let datatype = if DATE.is_match(value) {
        xsd::DATE
    } else if TIME.is_match(value) {
        xsd::TIME
    } else if DATE_TIME.is_match(value) {
        xsd::DATE_TIME
    } else if G_YEAR_MONTH.is_match(value) {
        xsd::G_YEAR_MONTH
    } else if G_YEAR.is_match(value) {
        xsd::G_YEAR
    } else if DURATION.is_match(value) && !value.ends_with(['P', 'T']) {
        xsd::DURATION
    } else {
        return None;
    };
    Some(Literal::new_typed_literal(value, datatype))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_need_at_least_one_component() {
        assert!(temporal_literal("P").is_none());
        assert!(temporal_literal("P1DT").is_none());
        assert!(temporal_literal("PT2H30M").is_some());
    }

    #[test]
    fn numbers_are_typed_by_their_lexical_form() {
        assert_eq!(numeric_literal("12"), Literal::new_typed_literal("12", xsd::INTEGER));
        assert_eq!(
            numeric_literal("1.5e3"),
            Literal::new_typed_literal("1.5e3", xsd::DOUBLE)
        );
        assert_eq!(numeric_literal("foo"), Literal::new_simple_literal("foo"));
    }
}

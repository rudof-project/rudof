//! The RDF conversion algorithm of <https://w3c.github.io/microdata-rdf/#rdf-conversion-algorithm>.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use prefixmap::IriRef;
use regex::Regex;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, Lang};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, XsdVocab};
use scraper::{ElementRef, Html};

use crate::{MicrodataError, Registry};

/// The elements of the document, indexed in tree order.
struct Element<'a> {
    element: ElementRef<'a>,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// The value of a property element, before items become subjects.
enum RawValue {
    Item(usize),
    Iri(IriS),
    Literal(ConcreteLiteral),
}

/// The value of a property: a resource (an item or a URL) or a literal.
enum PropertyValue<S> {
    Resource(S),
    Literal(ConcreteLiteral),
}

pub(crate) struct Extractor<'a, 'g, R: BuildRDF> {
    elements: Vec<Element<'a>>,
    ids: HashMap<&'a str, usize>,
    base: &'a IriS,
    registry: &'a Registry,
    rdf: &'g mut R,
    /// The subjects of the items that are generated or being generated.
    memory: HashMap<usize, R::Subject>,
    /// The items whose triples are being generated, to detect an item that is its own value.
    in_progress: HashSet<usize>,
}

impl<'a, 'g, R: BuildRDF> Extractor<'a, 'g, R> {
    pub(crate) fn new(document: &'a Html, base: &'a IriS, registry: &'a Registry, rdf: &'g mut R) -> Self {
        let mut extractor = Extractor {
            elements: Vec::new(),
            ids: HashMap::new(),
            base,
            registry,
            rdf,
            memory: HashMap::new(),
            in_progress: HashSet::new(),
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

    pub(crate) fn extract(mut self) -> Result<(), MicrodataError> {
        let top_level_items: Vec<usize> = (0..self.elements.len())
            .filter(|&i| {
                self.has_attr(i, "itemscope") && !self.has_attr(i, "itemprop") && !self.has_attr(i, "itemprop-reverse")
            })
            .collect();
        for item in top_level_items {
            self.generate_triples(item, None)?;
        }
        Ok(())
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
    ) -> Result<R::Subject, MicrodataError> {
        if self.in_progress.contains(&item) {
            return Err(MicrodataError::ItemRecursion {
                path: self.describe(item),
            });
        }
        if let Some(subject) = self.memory.get(&item) {
            return Ok(subject.clone());
        }
        let subject: R::Subject = match self.attr(item, "itemid").and_then(|id| self.resolve(id)) {
            Some(iri) => iri.into(),
            None => self.rdf.add_bnode().map_err(rdf_error)?.into(),
        };
        self.memory.insert(item, subject.clone());
        self.in_progress.insert(item);

        // Item types are the absolute URLs of itemtype.
        let types: Vec<IriS> = self
            .tokens(item, "itemtype")
            .into_iter()
            .filter_map(|token| IriS::new(token).ok())
            .collect();
        for item_type in &types {
            self.add_triple(subject.clone(), RdfVocab::rdf_type(), item_type.clone().into())?;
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
            let value: R::Term = match self.property_value(element, vocabulary)? {
                PropertyValue::Resource(resource) => resource.into(),
                PropertyValue::Literal(literal) => literal_term::<R>(literal),
            };
            for (predicate, name) in names {
                self.add_property(subject.clone(), &predicate, &name, vocabulary, value.clone())?;
            }
        }

        for element in reverse_properties {
            let names = self.property_names(element, "itemprop-reverse", vocabulary);
            if names.is_empty() {
                continue;
            }
            // A literal cannot be the subject of a reverse property, so it is ignored.
            let PropertyValue::Resource(value) = self.property_value(element, vocabulary)? else {
                continue;
            };
            for (predicate, name) in names {
                self.add_property(value.clone(), &predicate, &name, vocabulary, subject.clone().into())?;
            }
        }

        self.in_progress.remove(&item);
        Ok(subject)
    }

    fn add_triple(&mut self, subject: R::Subject, predicate: IriS, object: R::Term) -> Result<(), MicrodataError> {
        self.rdf.add_triple(subject, predicate, object).map_err(rdf_error)
    }

    /// Adds a property triple and the triples of its vocabulary expansion: the
    /// subPropertyOf and equivalentProperty rules of the registry.
    fn add_property(
        &mut self,
        subject: R::Subject,
        predicate: &IriS,
        name: &str,
        vocabulary: Option<&str>,
        object: R::Term,
    ) -> Result<(), MicrodataError> {
        self.add_triple(subject.clone(), predicate.clone(), object.clone())?;
        let Some(vocabulary) = vocabulary else {
            return Ok(());
        };
        // An absolute URL token is a name of the vocabulary when it starts with its prefix.
        let local_name = predicate
            .as_str()
            .strip_prefix(vocabulary)
            .map(|rest| rest.trim_start_matches('#'))
            .unwrap_or(name);
        let targets: Vec<IriS> = self
            .registry
            .expansions(vocabulary, local_name)
            .iter()
            .filter_map(|target| IriS::new(target).ok())
            .collect();
        for target in targets {
            self.add_triple(subject.clone(), target, object.clone())?;
        }
        Ok(())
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
    fn property_names(&self, element: usize, attribute: &str, vocabulary: Option<&str>) -> Vec<(IriS, String)> {
        let mut names: Vec<(IriS, String)> = Vec::new();
        for token in self.tokens(element, attribute) {
            let iri = match IriS::new(token) {
                Ok(iri) => Some(iri),
                Err(_) => match vocabulary {
                    Some(vocabulary) if vocabulary.ends_with(['/', '#']) => {
                        IriS::new(&format!("{vocabulary}{token}")).ok()
                    },
                    Some(vocabulary) => IriS::new(&format!("{vocabulary}#{token}")).ok(),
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

    /// The property value of an element. Items become their subjects.
    fn property_value(
        &mut self,
        element: usize,
        vocabulary: Option<&str>,
    ) -> Result<PropertyValue<R::Subject>, MicrodataError> {
        Ok(match self.raw_value(element) {
            RawValue::Item(item) => PropertyValue::Resource(self.generate_triples(item, vocabulary)?),
            RawValue::Iri(iri) => PropertyValue::Resource(iri.into()),
            RawValue::Literal(literal) => PropertyValue::Literal(literal),
        })
    }

    fn raw_value(&self, index: usize) -> RawValue {
        if self.has_attr(index, "itemscope") {
            return RawValue::Item(index);
        }
        if let Some(content) = self.attr(index, "content") {
            return RawValue::Literal(self.language_literal(index, content));
        }
        let element = self.elements[index].element;
        let url_attribute = match element.value().name() {
            "audio" | "embed" | "iframe" | "img" | "source" | "track" | "video" => Some("src"),
            "a" | "area" | "link" => Some("href"),
            "object" => Some("data"),
            _ => None,
        };
        if let Some(attribute) = url_attribute {
            return match self.attr(index, attribute).and_then(|url| self.resolve(url)) {
                Some(iri) => RawValue::Iri(iri),
                None => RawValue::Literal(ConcreteLiteral::str("")),
            };
        }
        RawValue::Literal(match element.value().name() {
            "data" | "meter" => numeric_literal(self.attr(index, "value").unwrap_or_default()),
            "time" => {
                let value = match self.attr(index, "datetime") {
                    Some(datetime) => datetime.to_string(),
                    None => element.text().collect(),
                };
                temporal_literal(&value).unwrap_or_else(|| self.language_literal(index, &value))
            },
            _ => self.language_literal(index, &element.text().collect::<String>()),
        })
    }

    /// A literal with the language of the element, if it has a valid one.
    fn language_literal(&self, index: usize, value: &str) -> ConcreteLiteral {
        match self.language(index).and_then(|language| Lang::new(language).ok()) {
            Some(language) => ConcreteLiteral::lang_str(value, language),
            None => ConcreteLiteral::str(value),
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

    fn resolve(&self, url: &str) -> Option<IriS> {
        self.base.resolve_str(url.trim()).ok()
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

fn rdf_error(error: impl std::fmt::Display) -> MicrodataError {
    MicrodataError::Rdf(error.to_string())
}

fn literal_term<R: BuildRDF>(literal: ConcreteLiteral) -> R::Term {
    let literal: R::Literal = literal.into();
    literal.into()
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

fn typed_literal(value: &str, datatype: IriS) -> ConcreteLiteral {
    ConcreteLiteral::lit_datatype(value, &IriRef::iri(datatype))
}

/// The value of a `data` or `meter` element, typed as xsd:integer or xsd:double if it can be.
fn numeric_literal(value: &str) -> ConcreteLiteral {
    if INTEGER.is_match(value) {
        typed_literal(value, XsdVocab::xsd_integer())
    } else if DOUBLE.is_match(value) {
        typed_literal(value, XsdVocab::xsd_double())
    } else {
        ConcreteLiteral::str(value)
    }
}

/// The value of a `time` element, if it has the lexical form of an XSD date or time type.
fn temporal_literal(value: &str) -> Option<ConcreteLiteral> {
    let datatype = if DATE.is_match(value) {
        XsdVocab::xsd_date()
    } else if TIME.is_match(value) {
        XsdVocab::xsd_time()
    } else if DATE_TIME.is_match(value) {
        XsdVocab::xsd_date_time()
    } else if G_YEAR_MONTH.is_match(value) {
        XsdVocab::xsd_g_year_month()
    } else if G_YEAR.is_match(value) {
        XsdVocab::xsd_g_year()
    } else if DURATION.is_match(value) && !value.ends_with(['P', 'T']) {
        XsdVocab::xsd_duration()
    } else {
        return None;
    };
    Some(typed_literal(value, datatype))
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
        assert_eq!(numeric_literal("12"), typed_literal("12", XsdVocab::xsd_integer()));
        assert_eq!(numeric_literal("1.5e3"), typed_literal("1.5e3", XsdVocab::xsd_double()));
        assert_eq!(numeric_literal("foo"), ConcreteLiteral::str("foo"));
    }
}

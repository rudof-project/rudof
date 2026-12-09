//! The processing sequence of RDFa Core 1.1 (<https://www.w3.org/TR/rdfa-core/#s_sequence>),
//! with the extensions of HTML+RDFa 1.1 (<https://www.w3.org/TR/rdfa-in-html/>).
//!
//! The comments `Step n` refer to the steps of section 7.5 of RDFa Core 1.1.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

use prefixmap::IriRef;
use regex::Regex;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, Lang};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, XsdVocab};
use scraper::{ElementRef, Html};

use crate::RdfaError;
use crate::initial_context::{DEFAULT_PREFIX, PREFIXES, TERMS, USES_VOCABULARY};

/// A list that `@inlist` builds. Elements that share it add items to it.
type List<T> = Rc<RefCell<Vec<T>>>;

/// The list mapping of the evaluation context. Child elements share it with their parent
/// until an element sets a new subject.
type ListMapping<T> = Rc<RefCell<BTreeMap<IriS, List<T>>>>;

/// A triple that waits for its subject or object in a descendant element.
enum Incomplete<T> {
    Forward(IriS),
    Reverse(IriS),
    List(List<T>),
}

/// The evaluation context of RDFa Core 1.1.
struct Context<S, T> {
    base: IriS,
    parent_subject: S,
    parent_object: Option<S>,
    /// Prefix (in lower case) to namespace IRI.
    prefixes: Rc<HashMap<String, String>>,
    /// Term (in lower case) to IRI.
    terms: Rc<HashMap<String, String>>,
    vocabulary: Option<String>,
    language: Option<String>,
    incomplete: Rc<Vec<Incomplete<T>>>,
    lists: ListMapping<T>,
}

impl<S: Clone, T> Clone for Context<S, T> {
    fn clone(&self) -> Self {
        Context {
            base: self.base.clone(),
            parent_subject: self.parent_subject.clone(),
            parent_object: self.parent_object.clone(),
            prefixes: self.prefixes.clone(),
            terms: self.terms.clone(),
            vocabulary: self.vocabulary.clone(),
            language: self.language.clone(),
            incomplete: self.incomplete.clone(),
            lists: self.lists.clone(),
        }
    }
}

/// The value of `@property`: a resource or a literal.
enum PropertyValue<S> {
    Resource(S),
    Literal(ConcreteLiteral),
}

pub(crate) struct Processor<'g, R: BuildRDF> {
    rdf: &'g mut R,
    /// The blank nodes with a label, such as `_:a`, so that each label is one node.
    labelled: HashMap<String, R::Subject>,
    /// The output, which property copying changes before it goes to `rdf`.
    triples: Vec<(R::Subject, IriS, R::Term)>,
}

impl<'g, R: BuildRDF> Processor<'g, R> {
    pub(crate) fn new(rdf: &'g mut R) -> Self {
        Processor {
            rdf,
            labelled: HashMap::new(),
            triples: Vec::new(),
        }
    }

    pub(crate) fn process(mut self, document: &Html, base: &IriS) -> Result<(), RdfaError> {
        let root = document.root_element();
        let base = document_base(root, base);
        let context = Context {
            base: base.clone(),
            parent_subject: base.into(),
            parent_object: None,
            prefixes: Rc::new(
                PREFIXES
                    .iter()
                    .map(|(p, iri)| (p.to_string(), iri.to_string()))
                    .collect(),
            ),
            terms: Rc::new(TERMS.iter().map(|(t, iri)| (t.to_string(), iri.to_string())).collect()),
            vocabulary: None,
            language: None,
            incomplete: Rc::new(Vec::new()),
            lists: Rc::new(RefCell::new(BTreeMap::new())),
        };
        self.element(root, &context, true)?;
        copy_properties::<R>(&mut self.triples);
        for (subject, predicate, object) in std::mem::take(&mut self.triples) {
            self.rdf.add_triple(subject, predicate, object).map_err(rdf_error)?;
        }
        Ok(())
    }

    fn element(
        &mut self,
        element: ElementRef<'_>,
        context: &Context<R::Subject, R::Term>,
        is_root: bool,
    ) -> Result<(), RdfaError> {
        // Step 1: local values, initialized from the evaluation context.
        let mut skip = false;
        let new_subject: Option<R::Subject>;
        let mut current_object: Option<R::Subject> = None;
        let mut typed_resource: Option<R::Subject> = None;
        let mut prefixes = context.prefixes.clone();
        let mut incomplete: Vec<Incomplete<R::Term>> = Vec::new();
        let mut lists = context.lists.clone();
        let mut language = context.language.clone();
        let mut vocabulary = context.vocabulary.clone();
        let attr = |name: &str| element.attr(name);

        // Step 2: @vocab.
        if let Some(vocab) = attr("vocab") {
            if vocab.trim().is_empty() {
                vocabulary = None;
            } else if let Ok(iri) = context.base.resolve_str(vocab.trim()) {
                self.add(
                    context.base.clone().into(),
                    IriS::new_unchecked(USES_VOCABULARY),
                    iri.clone().into(),
                )?;
                vocabulary = Some(iri.as_str().to_string());
            }
        }

        // Step 3: prefix mappings, from xmlns:* (HTML+RDFa) and then @prefix.
        let mut new_prefixes: Vec<(String, String)> = element
            .value()
            .attrs()
            .filter_map(|(name, value)| {
                name.strip_prefix("xmlns:")
                    .map(|p| (p.to_lowercase(), value.to_string()))
            })
            .collect();
        if let Some(prefix) = attr("prefix") {
            new_prefixes.extend(parse_prefix_attribute(prefix));
        }
        if !new_prefixes.is_empty() {
            let mut updated = (*prefixes).clone();
            for (prefix, iri) in new_prefixes {
                // `_` is reserved for blank nodes.
                if prefix != "_" {
                    updated.insert(prefix, iri);
                }
            }
            prefixes = Rc::new(updated);
        }

        // Step 4: the language, from xml:lang or lang.
        if let Some(lang) = attr("xml:lang").or_else(|| attr("lang")) {
            language = (!lang.trim().is_empty()).then(|| lang.trim().to_string());
        }

        let local = Local {
            base: &context.base,
            prefixes: &prefixes,
            terms: &context.terms,
            vocabulary: vocabulary.as_deref(),
        };

        let about = attr("about")
            .and_then(|v| self.safe_curie_or_iri(v, &local))
            .transpose()?;
        let resource = attr("resource")
            .and_then(|v| self.safe_curie_or_iri(v, &local))
            .transpose()?;
        let href = attr("href").and_then(|v| local.iri(v));
        let src = attr("src").and_then(|v| local.iri(v));
        let typeof_present = attr("typeof").is_some();
        let property_present = attr("property").is_some();

        // HTML+RDFa: with @property, the terms in @rel and @rev are ignored.
        let html_link_values = |name: &str| -> Option<String> {
            let value = attr(name)?;
            if !property_present {
                return Some(value.to_string());
            }
            let kept: Vec<&str> = value.split_ascii_whitespace().filter(|t| t.contains(':')).collect();
            (!kept.is_empty()).then(|| kept.join(" "))
        };
        let rel = html_link_values("rel");
        let rev = html_link_values("rev");

        // The root element acts as if it had an empty @about. In HTML+RDFa, head and body
        // without @about act as if @about held the parent object.
        let head_or_body = matches!(element.value().name(), "head" | "body");
        let root_about = || -> R::Subject {
            match (is_root, &context.parent_object) {
                (false, Some(parent_object)) if head_or_body => parent_object.clone(),
                _ => context.base.clone().into(),
            }
        };
        let is_root = is_root || (about.is_none() && head_or_body);

        if rel.is_none() && rev.is_none() {
            if property_present && attr("content").is_none() && attr("datatype").is_none() {
                // Step 5.1
                new_subject = match &about {
                    Some(about) => Some(about.clone()),
                    None if is_root => Some(root_about()),
                    None => context.parent_object.clone(),
                };
                if typeof_present {
                    typed_resource = match (&about, is_root) {
                        (Some(about), _) => Some(about.clone()),
                        (None, true) => Some(root_about()),
                        (None, false) => match resource
                            .clone()
                            .or_else(|| href.clone().map(Into::into))
                            .or_else(|| src.clone().map(Into::into))
                        {
                            Some(r) => Some(r),
                            None => Some(self.new_blank_node()?),
                        },
                    };
                    current_object = typed_resource.clone();
                }
            } else {
                // Step 5.2
                new_subject = if let Some(about) = &about {
                    Some(about.clone())
                } else if let Some(resource) = &resource {
                    Some(resource.clone())
                } else if let Some(href) = &href {
                    Some(href.clone().into())
                } else if let Some(src) = &src {
                    Some(src.clone().into())
                } else if is_root {
                    Some(root_about())
                } else if typeof_present {
                    Some(self.new_blank_node()?)
                } else {
                    if !property_present {
                        skip = true;
                    }
                    context.parent_object.clone()
                };
                if typeof_present {
                    typed_resource = new_subject.clone();
                }
            }
        } else {
            // Step 6
            new_subject = match &about {
                Some(about) => Some(about.clone()),
                None if is_root => Some(root_about()),
                None => context.parent_object.clone(),
            };
            if typeof_present && (about.is_some() || is_root) {
                typed_resource = new_subject.clone();
            }
            current_object = match resource
                .clone()
                .or_else(|| href.clone().map(Into::into))
                .or_else(|| src.clone().map(Into::into))
            {
                Some(object) => Some(object),
                None if typeof_present && about.is_none() => Some(self.new_blank_node()?),
                None => None,
            };
            if typeof_present && about.is_none() {
                typed_resource = current_object.clone();
            }
        }

        // Step 7: the types of the typed resource.
        if let (Some(typed), Some(types)) = (&typed_resource, attr("typeof")) {
            for token in types.split_ascii_whitespace() {
                if let Some(ty) = self.term_or_curie_or_iri(token, &local, true)? {
                    let ty: R::Term = ty.into();
                    self.add(typed.clone(), RdfVocab::rdf_type(), ty)?;
                }
            }
        }

        // Step 8: a new subject starts a new list mapping.
        if let Some(subject) = &new_subject
            && context.parent_object.as_ref() != Some(subject)
        {
            lists = Rc::new(RefCell::new(BTreeMap::new()));
        }

        let in_list = attr("inlist").is_some();
        let rel_predicates = self.predicates(rel.as_deref(), &local)?;
        let rev_predicates = self.predicates(rev.as_deref(), &local)?;

        if let Some(object) = &current_object {
            // Step 9: complete triples with @rel and @rev.
            if let Some(subject) = &new_subject {
                for predicate in &rel_predicates {
                    if in_list {
                        list_for(&lists, predicate).borrow_mut().push(object.clone().into());
                    } else {
                        self.add(subject.clone(), predicate.clone(), object.clone().into())?;
                    }
                }
                for predicate in &rev_predicates {
                    self.add(object.clone(), predicate.clone(), subject.clone().into())?;
                }
            }
        } else if rel.is_some() || rev.is_some() {
            // Step 10: incomplete triples, which wait for an object in a descendant.
            for predicate in rel_predicates {
                if in_list {
                    incomplete.push(Incomplete::List(list_for(&lists, &predicate)));
                } else {
                    incomplete.push(Incomplete::Forward(predicate));
                }
            }
            for predicate in rev_predicates {
                incomplete.push(Incomplete::Reverse(predicate));
            }
            current_object = Some(self.new_blank_node()?);
        }

        // Step 11: @property.
        if let Some(properties) = attr("property") {
            let predicates = self.predicates(Some(properties), &local)?;
            if !predicates.is_empty() {
                let value = self.property_value(
                    element,
                    &local,
                    language.as_deref(),
                    &resource,
                    &href,
                    &src,
                    &typed_resource,
                    rel.is_some() || rev.is_some(),
                )?;
                let value: R::Term = match value {
                    PropertyValue::Resource(resource) => resource.into(),
                    PropertyValue::Literal(literal) => {
                        let literal: R::Literal = literal.into();
                        literal.into()
                    },
                };
                for predicate in predicates {
                    if in_list {
                        list_for(&lists, &predicate).borrow_mut().push(value.clone());
                    } else if let Some(subject) = &new_subject {
                        self.add(subject.clone(), predicate, value.clone())?;
                    }
                }
            }
        }

        // Step 12: complete the incomplete triples of the parent with the new subject.
        if !skip && let Some(subject) = &new_subject {
            for triple in context.incomplete.iter() {
                match triple {
                    Incomplete::List(list) => list.borrow_mut().push(subject.clone().into()),
                    Incomplete::Forward(predicate) => {
                        self.add(
                            context.parent_subject.clone(),
                            predicate.clone(),
                            subject.clone().into(),
                        )?;
                    },
                    Incomplete::Reverse(predicate) => {
                        self.add(
                            subject.clone(),
                            predicate.clone(),
                            context.parent_subject.clone().into(),
                        )?;
                    },
                }
            }
        }

        // Step 13: the child elements.
        let child_context = if skip {
            Context {
                prefixes: prefixes.clone(),
                language: language.clone(),
                vocabulary: vocabulary.clone(),
                ..context.clone()
            }
        } else {
            Context {
                base: context.base.clone(),
                parent_subject: new_subject.clone().unwrap_or_else(|| context.parent_subject.clone()),
                parent_object: current_object
                    .clone()
                    .or_else(|| new_subject.clone())
                    .or_else(|| Some(context.parent_subject.clone())),
                prefixes: prefixes.clone(),
                terms: context.terms.clone(),
                vocabulary: vocabulary.clone(),
                language: language.clone(),
                incomplete: Rc::new(incomplete),
                lists: lists.clone(),
            }
        };
        for child in element.children().filter_map(ElementRef::wrap) {
            self.element(child, &child_context, false)?;
        }

        // Step 14: the lists that this element started.
        if !Rc::ptr_eq(&lists, &context.lists)
            && let Some(subject) = &new_subject
        {
            let lists: Vec<(IriS, Vec<R::Term>)> = lists
                .borrow()
                .iter()
                .map(|(p, l)| (p.clone(), l.borrow().clone()))
                .collect();
            for (predicate, items) in lists {
                let head = self.rdf_list(items)?;
                self.add(subject.clone(), predicate, head)?;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn property_value(
        &mut self,
        element: ElementRef<'_>,
        local: &Local<'_>,
        language: Option<&str>,
        resource: &Option<R::Subject>,
        href: &Option<IriS>,
        src: &Option<IriS>,
        typed_resource: &Option<R::Subject>,
        has_rel_or_rev: bool,
    ) -> Result<PropertyValue<R::Subject>, RdfaError> {
        let content = element.attr("content");
        let datetime = element.attr("datetime");
        let text = || element.text().collect::<String>();
        let lexical = || -> String { content.or(datetime).map(str::to_string).unwrap_or_else(text) };
        let plain = |value: &str| match language.and_then(|l| Lang::new(l).ok()) {
            Some(lang) => ConcreteLiteral::lang_str(value, lang),
            None => ConcreteLiteral::str(value),
        };
        if let Some(datatype) = element.attr("datatype") {
            if datatype.trim().is_empty() {
                return Ok(PropertyValue::Literal(plain(&lexical())));
            }
            if let Some(datatype) = local
                .term_or_curie_or_iri(datatype.trim())
                .and_then(|d| IriS::new(&d).ok())
            {
                let value = if [RDF_XML_LITERAL, RDF_HTML].contains(&datatype.as_str()) {
                    element.inner_html()
                } else {
                    lexical()
                };
                return Ok(PropertyValue::Literal(typed(&value, datatype)));
            }
        }
        if let Some(content) = content {
            return Ok(PropertyValue::Literal(plain(content)));
        }
        // HTML+RDFa: the value of @datetime, or the text of a time element, has a datatype
        // from its lexical form.
        if datetime.is_some() || element.value().name() == "time" {
            let value = datetime.map(str::to_string).unwrap_or_else(text);
            return Ok(PropertyValue::Literal(match temporal_datatype(&value) {
                Some(datatype) => typed(&value, datatype),
                None => plain(&value),
            }));
        }
        if !has_rel_or_rev {
            let link = resource
                .clone()
                .or_else(|| href.clone().map(Into::into))
                .or_else(|| src.clone().map(Into::into));
            if let Some(link) = link {
                return Ok(PropertyValue::Resource(link));
            }
        }
        // An @about with an invalid safe CURIE gives no subject, but it is present.
        if element.attr("typeof").is_some()
            && element.attr("about").is_none()
            && let Some(typed) = typed_resource
        {
            return Ok(PropertyValue::Resource(typed.clone()));
        }
        Ok(PropertyValue::Literal(plain(&text())))
    }

    /// The IRIs of a space-separated list of terms, CURIEs or absolute IRIs, for predicates.
    fn predicates(&mut self, value: Option<&str>, local: &Local<'_>) -> Result<Vec<IriS>, RdfaError> {
        let mut predicates = Vec::new();
        for token in value.unwrap_or_default().split_ascii_whitespace() {
            // A blank node cannot be a predicate.
            if let Some(iri) = local.term_or_curie_or_iri(token)
                && let Ok(iri) = IriS::new(&iri)
            {
                predicates.push(iri);
            }
        }
        Ok(predicates)
    }

    /// A term, CURIE or absolute IRI, as in @typeof. `_:` CURIEs are blank nodes.
    fn term_or_curie_or_iri(
        &mut self,
        token: &str,
        local: &Local<'_>,
        allow_blank: bool,
    ) -> Result<Option<R::Subject>, RdfaError> {
        if let Some(label) = token.strip_prefix("_:") {
            return if allow_blank {
                Ok(Some(self.labelled_blank_node(label)?))
            } else {
                Ok(None)
            };
        }
        Ok(local
            .term_or_curie_or_iri(token)
            .and_then(|iri| IriS::new(&iri).ok())
            .map(Into::into))
    }

    /// The value of @about or @resource: a safe CURIE (`[...]`), a CURIE or an IRI.
    fn safe_curie_or_iri(&mut self, value: &str, local: &Local<'_>) -> Option<Result<R::Subject, RdfaError>> {
        let value = value.trim();
        if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            // A safe CURIE that does not resolve makes the attribute be ignored.
            if let Some(label) = inner.strip_prefix("_:") {
                return Some(self.labelled_blank_node(label));
            }
            return local
                .curie(inner)
                .and_then(|iri| IriS::new(&iri).ok())
                .map(|iri| Ok(iri.into()));
        }
        if let Some(label) = value.strip_prefix("_:") {
            return Some(self.labelled_blank_node(label));
        }
        if let Some(iri) = local.curie(value).and_then(|iri| IriS::new(&iri).ok()) {
            return Some(Ok(iri.into()));
        }
        local.iri(value).map(|iri| Ok(iri.into()))
    }

    fn new_blank_node(&mut self) -> Result<R::Subject, RdfaError> {
        Ok(self.rdf.add_bnode().map_err(rdf_error)?.into())
    }

    fn labelled_blank_node(&mut self, label: &str) -> Result<R::Subject, RdfaError> {
        if let Some(node) = self.labelled.get(label) {
            return Ok(node.clone());
        }
        let node = self.new_blank_node()?;
        self.labelled.insert(label.to_string(), node.clone());
        Ok(node)
    }

    /// Adds the triples of an RDF collection and returns its head.
    fn rdf_list(&mut self, items: Vec<R::Term>) -> Result<R::Term, RdfaError> {
        let mut rest: R::Term = RdfVocab::rdf_nil().into();
        for item in items.into_iter().rev() {
            let node = self.new_blank_node()?;
            self.add(node.clone(), RdfVocab::rdf_first(), item)?;
            self.add(node.clone(), RdfVocab::rdf_rest(), rest)?;
            rest = node.into();
        }
        Ok(rest)
    }

    fn add(&mut self, subject: R::Subject, predicate: IriS, object: R::Term) -> Result<(), RdfaError> {
        self.triples.push((subject, predicate, object));
        Ok(())
    }
}

/// The mappings in scope at an element, for the resolution of terms, CURIEs and IRIs.
struct Local<'a> {
    base: &'a IriS,
    prefixes: &'a HashMap<String, String>,
    terms: &'a HashMap<String, String>,
    vocabulary: Option<&'a str>,
}

impl Local<'_> {
    /// An IRI reference, resolved against the base.
    fn iri(&self, value: &str) -> Option<IriS> {
        self.base.resolve_str(value.trim()).ok()
    }

    /// The IRI of a CURIE with a known prefix, or with the empty prefix.
    fn curie(&self, value: &str) -> Option<String> {
        let (prefix, reference) = value.split_once(':')?;
        if prefix.is_empty() {
            return Some(format!("{DEFAULT_PREFIX}{reference}"));
        }
        // `http://...` is an IRI, not a CURIE with the prefix `http`.
        if reference.starts_with("//") {
            return None;
        }
        self.prefixes
            .get(&prefix.to_lowercase())
            .map(|namespace| format!("{namespace}{reference}"))
    }

    /// A term, a CURIE or an absolute IRI, as in @property, @rel, @rev, @typeof and @datatype.
    fn term_or_curie_or_iri(&self, token: &str) -> Option<String> {
        if token.contains(':') {
            return self
                .curie(token)
                .or_else(|| IriS::new(token).ok().map(|iri| iri.as_str().to_string()));
        }
        if let Some(vocabulary) = self.vocabulary {
            return Some(format!("{vocabulary}{token}"));
        }
        self.terms
            .get(token)
            .or_else(|| self.terms.get(&token.to_lowercase()))
            .cloned()
    }
}

/// The base IRI of the document: the `href` of the first `base` element, if there is one.
fn document_base(root: ElementRef<'_>, base: &IriS) -> IriS {
    let base = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "base" && e.attr("href").is_some())
        .and_then(|e| base.resolve_str(e.attr("href")?.trim()).ok())
        .unwrap_or_else(|| base.clone());
    // The document IRI has no fragment, as `about=""` resolves against the base.
    base.resolve_str("").unwrap_or(base)
}

/// The mappings of a @prefix attribute: `prefix: IRI` pairs separated by white space.
fn parse_prefix_attribute(value: &str) -> Vec<(String, String)> {
    static PAIR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\S+):\s+(\S+)").expect("valid regular expression"));
    PAIR.captures_iter(value)
        .map(|c| (c[1].to_lowercase(), c[2].to_string()))
        .collect()
}

fn list_for<T>(lists: &ListMapping<T>, predicate: &IriS) -> List<T> {
    lists
        .borrow_mut()
        .entry(predicate.clone())
        .or_insert_with(|| Rc::new(RefCell::new(Vec::new())))
        .clone()
}

const RDF_XML_LITERAL: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral";
const RDF_HTML: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#HTML";

fn typed(value: &str, datatype: IriS) -> ConcreteLiteral {
    ConcreteLiteral::lit_datatype(value, &IriRef::iri(datatype))
}

const TIMEZONE: &str = r"(Z|[+-]\d{2}:\d{2})?";

fn anchored(pattern: &str) -> Regex {
    Regex::new(&format!("^(?:{pattern})$")).expect("valid regular expression")
}

static DATE: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"-?\d{{4,}}-\d{{2}}-\d{{2}}{TIMEZONE}")));
static TIME: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"\d{{2}}:\d{{2}}(:\d{{2}}(\.\d+)?)?{TIMEZONE}")));
static DATE_TIME: LazyLock<Regex> = LazyLock::new(|| {
    anchored(&format!(
        r"-?\d{{4,}}-\d{{2}}-\d{{2}}T\d{{2}}:\d{{2}}(:\d{{2}}(\.\d+)?)?{TIMEZONE}"
    ))
});
static G_YEAR_MONTH: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"-?\d{{4,}}-\d{{2}}{TIMEZONE}")));
static G_YEAR: LazyLock<Regex> = LazyLock::new(|| anchored(&format!(r"-?\d{{4,}}{TIMEZONE}")));
static DURATION: LazyLock<Regex> =
    LazyLock::new(|| anchored(r"-?P(\d+Y)?(\d+M)?(\d+D)?(T(\d+H)?(\d+M)?(\d+(\.\d+)?S)?)?"));

/// The XSD datatype of a date, time or duration, from its lexical form (HTML+RDFa 1.1).
fn temporal_datatype(value: &str) -> Option<IriS> {
    if DATE.is_match(value) {
        Some(XsdVocab::xsd_date())
    } else if TIME.is_match(value) {
        Some(XsdVocab::xsd_time())
    } else if DATE_TIME.is_match(value) {
        Some(XsdVocab::xsd_date_time())
    } else if G_YEAR_MONTH.is_match(value) {
        Some(XsdVocab::xsd_g_year_month())
    } else if G_YEAR.is_match(value) {
        Some(XsdVocab::xsd_g_year())
    } else if DURATION.is_match(value) && !value.ends_with(['P', 'T']) {
        Some(XsdVocab::xsd_duration())
    } else {
        None
    }
}

fn rdf_error(error: impl std::fmt::Display) -> RdfaError {
    RdfaError::Rdf(error.to_string())
}

const RDFA_COPY: &str = "http://www.w3.org/ns/rdfa#copy";
const RDFA_PATTERN: &str = "http://www.w3.org/ns/rdfa#Pattern";

/// Property copying of HTML+RDFa 1.1 (<https://www.w3.org/TR/rdfa-in-html/#property-copying>).
///
/// A resource with `rdfa:copy` to an `rdfa:Pattern` gets the triples of the pattern. Then the
/// `rdfa:copy` triples and the patterns that they reference are removed.
fn copy_properties<R: BuildRDF>(triples: &mut Vec<(R::Subject, IriS, R::Term)>) {
    let rdf_type = RdfVocab::rdf_type();
    let copy = IriS::new_unchecked(RDFA_COPY);
    let pattern_type: R::Term = IriS::new_unchecked(RDFA_PATTERN).into();
    let patterns: HashSet<R::Subject> = triples
        .iter()
        .filter(|(_, p, o)| *p == rdf_type && *o == pattern_type)
        .map(|(s, _, _)| s.clone())
        .collect();
    let as_pattern =
        |term: &R::Term| -> Option<R::Subject> { R::term_as_subject(term).ok().filter(|s| patterns.contains(s)) };
    let mut present: HashSet<(R::Subject, IriS, R::Term)> = triples.iter().cloned().collect();
    let mut referenced: HashSet<R::Subject> = HashSet::new();
    // A pattern can hold more rdfa:copy triples, so copy until nothing changes.
    loop {
        let mut copied = Vec::new();
        for (subject, _, object) in triples.iter().filter(|(_, p, _)| *p == copy) {
            let Some(pattern) = as_pattern(object) else {
                continue;
            };
            referenced.insert(pattern.clone());
            for (_, p, o) in triples.iter().filter(|(s, _, _)| *s == pattern) {
                let is_pattern_type = *p == rdf_type && *o == pattern_type;
                let triple = (subject.clone(), p.clone(), o.clone());
                if !is_pattern_type && !present.contains(&triple) {
                    copied.push(triple);
                }
            }
        }
        if copied.is_empty() {
            break;
        }
        for triple in copied {
            if present.insert(triple.clone()) {
                triples.push(triple);
            }
        }
    }
    triples.retain(|(s, p, o)| !referenced.contains(s) && !(*p == copy && as_pattern(o).is_some()));
}

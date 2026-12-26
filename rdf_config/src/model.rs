use crate::RdfConfigError;
use std::collections::HashSet;
use std::fmt::{self, Display, Formatter};
use yaml_rust2::Yaml;

type Result<T> = std::result::Result<T, RdfConfigError>;

/// The content of a `model.yaml` file. [`Display`] writes it as YAML.
///
/// The names and the IRIs are the text of the file, because only the prefixes tell which strings
/// are IRIs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub subjects: Vec<Subject>,
}

/// A kind of node of the dataset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subject {
    /// It is `None` in `[]`.
    pub name: Option<String>,
    /// IRIs, or `[]` if the subject is a blank node.
    pub examples: Vec<String>,
    pub predicates: Vec<Predicate>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Predicate {
    /// An IRI, or `a`.
    pub name: String,
    /// It is `None` if the predicate has no suffix.
    pub cardinality: Option<Cardinality>,
    pub objects: Vec<Object>,
}

/// The suffix of a predicate, such as `?` or `{2,5}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cardinality {
    pub min: u32,
    pub max: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    /// The name of the variable in the SPARQL queries.
    pub name: Option<String>,
    pub value: ObjectValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjectValue {
    /// Example values, or the names of other subjects. It can be empty.
    Examples(Vec<Scalar>),
    /// The predicates of a blank node.
    BlankNode(Vec<Predicate>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    String(String),
    Integer(i64),
    Real(String),
    Boolean(bool),
    /// A date, or a date with a time, without quotes.
    Timestamp(String),
}

fn invalid(place: &str, error: impl Into<String>) -> RdfConfigError {
    RdfConfigError::InvalidModel {
        place: if place.is_empty() {
            String::new()
        } else {
            format!(" in {place}")
        },
        error: error.into(),
    }
}

impl Model {
    pub fn from_yaml(yaml: &Yaml) -> Result<Self> {
        let Yaml::Array(items) = yaml else {
            return Err(invalid("", "expected a list of subjects"));
        };
        let mut subjects = Vec::new();
        for item in items {
            let Yaml::Hash(entries) = item else {
                return Err(invalid("", "expected a subject with its predicates"));
            };
            for (key, predicates) in entries {
                subjects.push(Subject::from_yaml(key, predicates)?);
            }
        }
        Ok(Model { subjects })
    }

    /// The dates with quotes are strings.
    pub(crate) fn quote_dates(&mut self, quoted: &HashSet<String>) {
        fn visit(predicates: &mut [Predicate], quoted: &HashSet<String>) {
            for object in predicates.iter_mut().flat_map(|predicate| &mut predicate.objects) {
                match &mut object.value {
                    ObjectValue::BlankNode(predicates) => visit(predicates, quoted),
                    ObjectValue::Examples(examples) => {
                        for example in examples {
                            if let Scalar::Timestamp(text) = example
                                && quoted.contains(text)
                            {
                                *example = Scalar::String(std::mem::take(text));
                            }
                        }
                    },
                }
            }
        }
        if !quoted.is_empty() {
            self.subjects
                .iter_mut()
                .for_each(|subject| visit(&mut subject.predicates, quoted));
        }
    }
}

impl Subject {
    fn from_yaml(key: &Yaml, predicates: &Yaml) -> Result<Self> {
        let (name, examples) = match key {
            key if is_blank_node(key) => (None, Vec::new()),
            Yaml::String(key) => {
                let mut words = key.split_whitespace().map(str::to_owned);
                (words.next(), words.collect())
            },
            _ => return Err(invalid("", "expected the name of a subject")),
        };
        let place = name.as_deref().unwrap_or("[]");
        Ok(Subject {
            predicates: read_predicates(predicates, place)?,
            name,
            examples,
        })
    }
}

fn is_blank_node(yaml: &Yaml) -> bool {
    matches!(yaml, Yaml::Array(items) if items.is_empty())
}

fn read_predicates(yaml: &Yaml, place: &str) -> Result<Vec<Predicate>> {
    let items = match yaml {
        Yaml::Array(items) => &items[..],
        Yaml::Null => &[],
        _ => return Err(invalid(place, "expected a list of predicates")),
    };
    let mut predicates = Vec::new();
    for item in items {
        let Yaml::Hash(entries) = item else {
            return Err(invalid(place, "expected a predicate with its objects"));
        };
        for (key, objects) in entries {
            let Yaml::String(key) = key else {
                return Err(invalid(place, "expected the name of a predicate"));
            };
            let key = key.trim();
            let place = format!("{place}, {key}");
            let (name, cardinality) = split_cardinality(key).map_err(|error| invalid(&place, error))?;
            predicates.push(Predicate {
                name: name.to_owned(),
                cardinality,
                objects: read_objects(objects, &place)?,
            });
        }
    }
    Ok(predicates)
}

fn split_cardinality(key: &str) -> std::result::Result<(&str, Option<Cardinality>), String> {
    for (suffix, min, max) in [("?", 0, Some(1)), ("*", 0, None), ("+", 1, None)] {
        if let Some(name) = key.strip_suffix(suffix) {
            return Ok((name.trim_end(), Some(Cardinality { min, max })));
        }
    }
    let Some((name, range)) = key.strip_suffix('}').and_then(|key| key.rsplit_once('{')) else {
        return Ok((key, None));
    };
    let number = |text: &str| {
        let text = text.trim();
        let error = |_| format!("{{{range}}} is not a cardinality");
        if text.is_empty() {
            Ok(None)
        } else {
            text.parse::<u32>().map(Some).map_err(error)
        }
    };
    let cardinality = if let Some((min, max)) = range.split_once(',') {
        Cardinality {
            min: number(min)?.unwrap_or(0),
            max: number(max)?,
        }
    } else {
        let n = number(range)?.ok_or("{} is not a cardinality")?;
        Cardinality { min: n, max: Some(n) }
    };
    if cardinality.max.is_some_and(|max| max < cardinality.min) {
        return Err("the minimum is greater than the maximum".to_owned());
    }
    Ok((name.trim_end(), Some(cardinality)))
}

fn read_objects(yaml: &Yaml, place: &str) -> Result<Vec<Object>> {
    let items = match yaml {
        Yaml::Null | Yaml::BadValue => return Err(invalid(place, "there are no objects")),
        Yaml::Array(items) => &items[..],
        // The object can be here without a list
        item => std::slice::from_ref(item),
    };
    let mut objects = Vec::new();
    for item in items {
        let Yaml::Hash(entries) = item else {
            objects.push(Object {
                name: None,
                value: read_value(item, place)?,
            });
            continue;
        };
        for (key, value) in entries {
            objects.push(if is_blank_node(key) {
                Object {
                    name: None,
                    value: ObjectValue::BlankNode(read_predicates(value, &format!("{place}, []"))?),
                }
            } else {
                Object {
                    name: Some(read_name(key).ok_or_else(|| invalid(place, "expected the name of an object"))?),
                    value: read_value(value, place)?,
                }
            });
        }
    }
    Ok(objects)
}

fn read_name(key: &Yaml) -> Option<String> {
    match key {
        Yaml::String(name) | Yaml::Real(name) => Some(name.trim().to_owned()),
        Yaml::Integer(n) => Some(n.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn read_value(yaml: &Yaml, place: &str) -> Result<ObjectValue> {
    if is_blank_node(yaml) {
        return Ok(ObjectValue::BlankNode(Vec::new()));
    }
    let examples = match yaml {
        Yaml::Null => Vec::new(),
        // The list of a list is a list of blank nodes, such as `[[], []]`
        Yaml::Array(items) if items.iter().all(is_blank_node) => return Ok(ObjectValue::BlankNode(Vec::new())),
        Yaml::Array(items) => items.iter().map(read_scalar).collect::<Option<_>>().unwrap_or_default(),
        scalar => read_scalar(scalar).into_iter().collect(),
    };
    if examples.is_empty() && !yaml.is_null() {
        return Err(invalid(place, "expected an example value or a list of example values"));
    }
    Ok(ObjectValue::Examples(examples))
}

impl Scalar {
    /// What YAML reads if the text has no quotes.
    pub fn from_plain_text(text: &str) -> Option<Self> {
        read_scalar(&Yaml::from_str(text))
    }
}

fn read_scalar(yaml: &Yaml) -> Option<Scalar> {
    Some(match yaml {
        Yaml::String(text) if is_timestamp(text) => Scalar::Timestamp(text.clone()),
        Yaml::String(text) => Scalar::String(text.clone()),
        Yaml::Integer(n) => Scalar::Integer(*n),
        Yaml::Real(text) => Scalar::Real(text.clone()),
        Yaml::Boolean(b) => Scalar::Boolean(*b),
        _ => return None,
    })
}

/// If the text is `2020-05-21`, or a date and a time such as `2020-05-21T10:00:00Z`.
pub(crate) fn is_timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    let is_date = |date: &[u8]| {
        date.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
    };
    match bytes.len() {
        0..10 => false,
        10 => is_date(bytes),
        _ => {
            is_date(&bytes[..10])
                && matches!(bytes[10], b'T' | b't' | b' ')
                && bytes[11..].contains(&b':')
                && bytes[11..]
                    .iter()
                    .all(|b| b.is_ascii_digit() || matches!(b, b':' | b'.' | b'+' | b'-' | b'Z' | b' '))
        },
    }
}

impl Display for Model {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for subject in &self.subjects {
            let words = subject.name.iter().chain(&subject.examples).map(String::as_str);
            let key = words.collect::<Vec<_>>().join(" ");
            let key = if key.is_empty() { "[]".to_owned() } else { quote(&key) };
            write!(f, "- {key}:")?;
            write_predicates(f, &subject.predicates, 1)?;
        }
        if self.subjects.is_empty() {
            writeln!(f, "[]")
        } else {
            Ok(())
        }
    }
}

fn write_predicates(f: &mut Formatter<'_>, predicates: &[Predicate], depth: usize) -> fmt::Result {
    if predicates.is_empty() {
        return writeln!(f, " []");
    }
    writeln!(f)?;
    let indent = "    ".repeat(depth);
    for predicate in predicates {
        let cardinality = predicate.cardinality.map(|c| c.to_string()).unwrap_or_default();
        write!(f, "{indent}- {}:", quote(&format!("{}{cardinality}", predicate.name)))?;
        if let [
            Object {
                name: None,
                value: ObjectValue::Examples(examples),
            },
        ] = &predicate.objects[..]
            && let [example] = &examples[..]
        {
            writeln!(f, " {example}")?;
            continue;
        }
        writeln!(f)?;
        for object in &predicate.objects {
            write!(f, "{indent}    -")?;
            match (&object.name, &object.value) {
                (None, ObjectValue::BlankNode(predicates)) => {
                    write!(f, " []:")?;
                    write_predicates(f, predicates, depth + 2)?;
                },
                (Some(name), ObjectValue::BlankNode(_)) => writeln!(f, " {}: []", quote(name))?,
                (name, ObjectValue::Examples(examples)) => {
                    if let Some(name) = name {
                        write!(f, " {}:", quote(name))?;
                    }
                    match &examples[..] {
                        [] => writeln!(f)?,
                        [example] => writeln!(f, " {example}")?,
                        examples => {
                            writeln!(f)?;
                            let mut examples = examples.iter();
                            examples.try_for_each(|example| writeln!(f, "{indent}        - {example}"))?;
                        },
                    }
                },
            }
        }
    }
    Ok(())
}

impl Display for Cardinality {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match (self.min, self.max) {
            (0, Some(1)) => write!(f, "?"),
            (0, None) => write!(f, "*"),
            (1, None) => write!(f, "+"),
            (min, None) => write!(f, "{{{min},}}"),
            (min, Some(max)) if min == max => write!(f, "{{{min}}}"),
            (min, Some(max)) => write!(f, "{{{min},{max}}}"),
        }
    }
}

impl Display for Scalar {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Scalar::String(text) => f.write_str(&quote(text)),
            Scalar::Integer(n) => write!(f, "{n}"),
            Scalar::Real(text) | Scalar::Timestamp(text) => f.write_str(text),
            Scalar::Boolean(b) => write!(f, "{b}"),
        }
    }
}

/// Adds quotes to a string if YAML 1.1, which rdf-config uses, or YAML 1.2 can read it as something
/// else.
pub(crate) fn quote(text: &str) -> String {
    let is_word = !["true", "false", "null", "yes", "no", "on", "off", "y", "n"]
        .iter()
        .any(|word| text.eq_ignore_ascii_case(word));
    let is_plain = is_word
        && text.starts_with(|c: char| c.is_alphabetic() || matches!(c, '<' | '_'))
        && !text.ends_with(|c: char| c == ':' || c.is_whitespace())
        && !text.contains(": ")
        && !text.contains(" #")
        && !text.contains(char::is_control);
    if is_plain {
        text.to_owned()
    } else if text.contains(char::is_control) || !text.contains(['"', '\\']) {
        let mut quoted = String::from('"');
        for c in text.chars() {
            match c {
                '"' => quoted.push_str("\\\""),
                '\\' => quoted.push_str("\\\\"),
                '\n' => quoted.push_str("\\n"),
                '\r' => quoted.push_str("\\r"),
                '\t' => quoted.push_str("\\t"),
                c if c.is_control() => quoted.push_str(&format!("\\u{:04x}", u32::from(c))),
                c => quoted.push(c),
            }
        }
        quoted + "\""
    } else {
        format!("'{}'", text.replace('\'', "''"))
    }
}

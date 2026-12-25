//! The YAML syntax of CoShaMo.

use crate::{Cardinality, CoShaMo, CoShaMoError, Property, Shape, ShapeLabel, ValueConstraint};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use std::fmt::Write;
use std::str::FromStr;
use yaml_rust2::yaml::Hash;
use yaml_rust2::{Yaml, YamlLoader};

type Result<T> = std::result::Result<T, CoShaMoError>;

impl CoShaMo {
    /// Reads a model in the YAML syntax.
    pub fn from_yaml(source: &str) -> Result<Self> {
        let docs = YamlLoader::load_from_str(source).map_err(|e| CoShaMoError::invalid_document(e.to_string()))?;
        let [doc] = docs.as_slice() else {
            return Err(CoShaMoError::invalid_document(format!(
                "expected one YAML document, found {}",
                docs.len()
            )));
        };
        let root = mapping(doc, "the document")?;
        check_keys(root, &["prefixes", "shapes"], "the document")?;

        let mut prefixmap = PrefixMap::new();
        for (alias, iri) in entries(root, "prefixes")? {
            prefixmap.add_prefix(string(alias, "a prefix")?, parse_iri(string(iri, "a prefix IRI")?)?);
        }

        let mut coshamo = CoShaMo::new();
        for (label, shape) in entries(root, "shapes")? {
            let label = string(label, "a shape label")?;
            let shape = read_shape(shape, label, &prefixmap)?;
            coshamo.add_shape(resolve_label(label, &prefixmap)?, shape)?;
        }
        Ok(coshamo.with_prefixmap(prefixmap))
    }

    /// Writes the model in the YAML syntax.
    pub fn to_yaml(&self) -> String {
        let mut out = String::new();
        // Writing to a String cannot fail
        let _ = self.write_yaml(&mut out);
        out
    }

    fn write_yaml(&self, out: &mut String) -> std::fmt::Result {
        if !self.prefixmap().is_empty() {
            writeln!(out, "prefixes:")?;
            for (alias, iri) in self.prefixmap().iter() {
                writeln!(out, "  {}: {}", scalar(alias), scalar(iri.as_str()))?;
            }
        }
        if self.shapes().is_empty() {
            return writeln!(out, "shapes: {{}}");
        }
        // Only prefixes are used: the YAML syntax has no base IRI
        let names = self.prefixmap().clone().without_rich_qualifying().with_base(None);
        let label = |label: &ShapeLabel| match label {
            ShapeLabel::Iri(iri) => scalar(&names.qualify(iri)),
            ShapeLabel::BNode(id) => scalar(&format!("_:{id}")),
        };
        writeln!(out, "shapes:")?;
        for (shape_label, shape) in self.shapes() {
            if *shape == Shape::default() {
                writeln!(out, "  {}: {{}}", label(shape_label))?;
                continue;
            }
            writeln!(out, "  {}:", label(shape_label))?;
            if !shape.target_classes().is_empty() {
                let classes = shape.target_classes().iter().map(|c| scalar(&names.qualify(c)));
                writeln!(out, "    targetClass: {}", one_or_many(classes.collect()))?;
            }
            if shape.closed() {
                writeln!(out, "    closed: true")?;
            }
            if shape.properties().is_empty() {
                continue;
            }
            writeln!(out, "    properties:")?;
            for (predicate, property) in shape.properties() {
                let mut values: Vec<(&str, Vec<String>)> = Vec::new();
                for constraint in property.value().conjuncts() {
                    let (key, value) = match constraint {
                        ValueConstraint::Datatype(iri) => ("datatype", scalar(&names.qualify(iri))),
                        ValueConstraint::NodeKind(nk) => ("nodeKind", nk.to_string()),
                        ValueConstraint::Class(iri) => ("class", scalar(&names.qualify(iri))),
                        ValueConstraint::Ref(reference) => ("shape", label(reference)),
                        ValueConstraint::Any | ValueConstraint::And(_) => continue,
                    };
                    match values.last_mut() {
                        Some((last, list)) if *last == key => list.push(value),
                        _ => values.push((key, vec![value])),
                    }
                }
                let mut fields: Vec<String> = values
                    .into_iter()
                    .map(|(key, list)| format!("{key}: {}", one_or_many(list)))
                    .collect();
                if property.cardinality() != Cardinality::ONE {
                    fields.push(format!("card: {}", property.cardinality()));
                }
                let predicate = scalar(&names.qualify(predicate));
                if fields.is_empty() {
                    writeln!(out, "      {predicate}: {{}}")?;
                } else {
                    writeln!(out, "      {predicate}: {{ {} }}", fields.join(", "))?;
                }
            }
        }
        Ok(())
    }
}

/// `a`, or `[a, b]`
fn one_or_many(mut items: Vec<String>) -> String {
    if items.len() == 1 {
        items.remove(0)
    } else {
        format!("[{}]", items.join(", "))
    }
}

fn read_shape(yaml: &Yaml, label: &str, prefixmap: &PrefixMap) -> Result<Shape> {
    let mut shape = Shape::new();
    let Some(fields) = optional_mapping(yaml, label)? else {
        return Ok(shape);
    };
    check_keys(fields, &["targetClass", "closed", "properties"], label)?;
    if let Some(closed) = fields.get(&Yaml::String("closed".to_owned())) {
        let closed = closed
            .as_bool()
            .ok_or_else(|| CoShaMoError::invalid_document(format!("closed is not a boolean in {label}")))?;
        shape = shape.with_closed(closed);
    }
    if let Some(classes) = fields.get(&Yaml::String("targetClass".to_owned())) {
        let classes = strings(classes, "targetClass")?;
        let classes = classes.into_iter().map(|class| resolve_iri(class, prefixmap));
        shape = shape.with_target_classes(classes.collect::<Result<Vec<_>>>()?);
    }
    for (predicate, property) in entries(fields, "properties")? {
        let name = string(predicate, "a predicate")?;
        let property = read_property(property, name, prefixmap)?;
        if shape.add_property(resolve_iri(name, prefixmap)?, property).is_some() {
            return Err(CoShaMoError::invalid_document(format!(
                "the predicate {name} appears twice in the shape {label}"
            )));
        }
    }
    Ok(shape)
}

fn read_property(yaml: &Yaml, name: &str, prefixmap: &PrefixMap) -> Result<Property> {
    let Some(fields) = optional_mapping(yaml, name)? else {
        return Ok(Property::default());
    };
    let mut values = Vec::new();
    let mut cardinality = Cardinality::ONE;
    for (key, value) in fields {
        match string(key, "a key")? {
            "datatype" => {
                for iri in strings(value, "datatype")? {
                    values.push(ValueConstraint::Datatype(resolve_iri(iri, prefixmap)?));
                }
            },
            "nodeKind" => {
                for node_kind in strings(value, "nodeKind")? {
                    values.push(ValueConstraint::NodeKind(node_kind.parse()?));
                }
            },
            "class" => {
                for iri in strings(value, "class")? {
                    values.push(ValueConstraint::Class(resolve_iri(iri, prefixmap)?));
                }
            },
            "shape" => {
                for label in strings(value, "shape")? {
                    values.push(ValueConstraint::Ref(resolve_label(label, prefixmap)?));
                }
            },
            "card" => {
                cardinality = match value {
                    Yaml::Integer(n) => n.to_string().parse()?,
                    _ => string(value, "card")?.parse()?,
                }
            },
            other => return Err(unknown_key(other, name)),
        }
    }
    Ok(Property::new(ValueConstraint::and(values), cardinality))
}

fn mapping<'a>(yaml: &'a Yaml, context: &str) -> Result<&'a Hash> {
    yaml.as_hash()
        .ok_or_else(|| CoShaMoError::invalid_document(format!("{context} is not a mapping")))
}

/// A mapping, or `None` if there is no value, as in `ex:p1:`
fn optional_mapping<'a>(yaml: &'a Yaml, context: &str) -> Result<Option<&'a Hash>> {
    if yaml.is_null() {
        Ok(None)
    } else {
        mapping(yaml, context).map(Some)
    }
}

/// The entries of the mapping in `key`, which can be missing.
fn entries<'a>(parent: &'a Hash, key: &str) -> Result<Vec<(&'a Yaml, &'a Yaml)>> {
    match parent.get(&Yaml::String(key.to_owned())) {
        None => Ok(Vec::new()),
        Some(yaml) => Ok(optional_mapping(yaml, key)?
            .map(|m| m.iter().collect())
            .unwrap_or_default()),
    }
}

fn string<'a>(yaml: &'a Yaml, context: &str) -> Result<&'a str> {
    yaml.as_str()
        .ok_or_else(|| CoShaMoError::invalid_document(format!("{context} is not a string: {yaml:?}")))
}

/// A string or a list of strings.
fn strings<'a>(yaml: &'a Yaml, context: &str) -> Result<Vec<&'a str>> {
    match yaml {
        Yaml::Array(items) => items.iter().map(|item| string(item, context)).collect(),
        _ => Ok(vec![string(yaml, context)?]),
    }
}

fn check_keys(mapping: &Hash, allowed: &[&str], context: &str) -> Result<()> {
    for key in mapping.keys() {
        let key = string(key, "a key")?;
        if !allowed.contains(&key) {
            return Err(unknown_key(key, context));
        }
    }
    Ok(())
}

fn unknown_key(key: &str, context: &str) -> CoShaMoError {
    CoShaMoError::invalid_document(format!("unknown key {key} in {context}"))
}

fn resolve_label(name: &str, prefixmap: &PrefixMap) -> Result<ShapeLabel> {
    match name.strip_prefix("_:") {
        Some(id) => Ok(ShapeLabel::BNode(id.to_owned())),
        None => Ok(ShapeLabel::Iri(resolve_iri(name, prefixmap)?)),
    }
}

/// Resolves `<iri>` or `prefix:local`.
///
/// It does not use `PrefixMap::resolve`, which inserts a `/` after a prefix that ends with neither
/// `/` nor `#`, so that it is not the inverse of `PrefixMap::qualify`.
fn resolve_iri(name: &str, prefixmap: &PrefixMap) -> Result<IriS> {
    if let Some(iri) = name.strip_prefix('<').and_then(|rest| rest.strip_suffix('>')) {
        return parse_iri(iri);
    }
    let unresolved = |error: String| CoShaMoError::UnresolvedName {
        name: name.to_owned(),
        error,
    };
    let (alias, local) = name
        .split_once(':')
        .ok_or_else(|| unresolved("expected prefix:local or <iri>".to_owned()))?;
    let namespace = prefixmap
        .find(alias)
        .ok_or_else(|| unresolved(format!("unknown prefix {alias}")))?;
    parse_iri(&format!("{namespace}{local}"))
}

fn parse_iri(iri: &str) -> Result<IriS> {
    IriS::from_str(iri).map_err(|e| CoShaMoError::UnresolvedName {
        name: iri.to_owned(),
        error: e.to_string(),
    })
}

/// Quotes a string only if it is not a valid plain scalar in every YAML context.
///
/// yaml-rust2 has an emitter, but it quotes every string with a colon, such as `ex:name`.
fn scalar(s: &str) -> String {
    let plain_start = |c: char| c.is_alphanumeric() || matches!(c, '_' | '<');
    let plain_char = |c: char| c.is_alphanumeric() || "_-.:/#<>~%?=&+@!$*;()".contains(c);
    let plain = s.contains(':') && s.starts_with(plain_start) && !s.ends_with(':') && s.chars().all(plain_char);
    let is_word = !s.is_empty()
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_alphanumeric())
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "y" | "n" | "inf" | "nan" | "infinity"
        );
    if plain || is_word {
        s.to_owned()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NodeKind;

    fn iri(s: &str) -> IriS {
        IriS::from_str(s).unwrap()
    }

    fn error(source: &str) -> String {
        CoShaMo::from_yaml(source).unwrap_err().to_string()
    }

    #[test]
    fn reads_every_construct() {
        let coshamo = CoShaMo::from_yaml(
            r#"
prefixes:
  "": http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  :Person:
    properties:
      :id:
      :name: { datatype: xsd:string }
      :home: { nodeKind: IRI, card: 0..1 }
      :pair: { card: 2 }
      <http://other.org/knows>: { shape: _:friend, card: 0..* }
  _:friend: {}
"#,
        )
        .unwrap();

        let friend = ShapeLabel::BNode("friend".to_owned());
        let mut person = Shape::new();
        person.add_property(iri("http://example.org/id"), Property::default());
        person.add_property(
            iri("http://example.org/name"),
            Property::new(
                ValueConstraint::Datatype(iri("http://www.w3.org/2001/XMLSchema#string")),
                Cardinality::ONE,
            ),
        );
        person.add_property(
            iri("http://example.org/home"),
            Property::new(ValueConstraint::NodeKind(NodeKind::Iri), Cardinality::new(0, Some(1))),
        );
        person.add_property(
            iri("http://example.org/pair"),
            Property::new(ValueConstraint::Any, Cardinality::new(2, Some(2))),
        );
        person.add_property(
            iri("http://other.org/knows"),
            Property::new(ValueConstraint::Ref(friend.clone()), Cardinality::new(0, None)),
        );
        assert_eq!(coshamo.shapes().len(), 2);
        assert_eq!(
            coshamo.shape(&ShapeLabel::Iri(iri("http://example.org/Person"))),
            Some(&person)
        );
        assert_eq!(coshamo.shape(&friend), Some(&Shape::new()));
    }

    #[test]
    fn writes_minimal_yaml() {
        let source = r#"prefixes:
  ex: http://example.org/
  "": http://example.org/ns#
  true: http://example.org/true/
shapes:
  ex:Person:
    properties:
      ex:id: {}
      ":name": { datatype: ":string", card: 0..1 }
      <http://other.org/a,b>: { nodeKind: NonLiteral, card: 2 }
      ex:knows: { shape: _:friend, card: 0..* }
      ex:boss: { nodeKind: IRI, class: ex:Person, shape: [ex:Person, _:friend] }
  ex:Empty:
    targetClass: ex:Empty
  ex:None:
    targetClass: [ex:C1, ex:C2]
    closed: true
  _:friend: {}
"#;
        // `true` is not a string without quotes, and a comma ends a value in { }
        let source = source
            .replace("  true:", "  \"true\":")
            .replace("<http://other.org/a,b>", "\"<http://other.org/a,b>\"");
        assert_eq!(CoShaMo::from_yaml(&source).unwrap().to_yaml(), source);
    }

    #[test]
    fn a_prefix_can_end_with_any_character() {
        let source = "prefixes:\n  s: http://example.org/S\nshapes:\n  s:1: {}\n  \"s:\": {}\n";
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        assert!(coshamo.shape(&ShapeLabel::Iri(iri("http://example.org/S1"))).is_some());
        assert!(coshamo.shape(&ShapeLabel::Iri(iri("http://example.org/S"))).is_some());
        assert_eq!(coshamo.to_yaml(), source);
    }

    #[test]
    fn empty_model() {
        assert_eq!(CoShaMo::new().to_yaml(), "shapes: {}\n");
        assert!(CoShaMo::from_yaml("shapes: {}").unwrap().shapes().is_empty());
    }

    #[test]
    fn mistakes_are_errors() {
        let property =
            |p: &str| format!("prefixes: {{ ex: http://e.org/ }}\nshapes:\n  ex:S:\n    properties:\n      {p}");
        assert!(error("").contains("found 0"));
        assert!(error("- a").contains("not a mapping"));
        assert!(error("shape: {}").contains("unknown key shape"));
        assert!(error("shapes: { ex:S: {} }").contains("unknown prefix ex"));
        assert!(error("shapes: { S: {} }").contains("expected prefix:local"));
        assert!(error(&property("ex:p: { datatipe: ex:d }")).contains("unknown key datatipe"));
        assert!(error(&property("ex:p: { nodeKind: iri }")).contains("unknown node kind iri"));
        assert!(error(&property("ex:p: { card: many }")).contains("Invalid cardinality: many"));
        assert!(error(&property("ex:p: { shape: [ex:S, 1] }")).contains("shape is not a string"));
        assert!(error("shapes: { _:s: { closed: maybe } }").contains("closed is not a boolean"));
        assert!(error(&property("ex:p: {}\n      <http://e.org/p>: {}")).contains("appears twice"));
        assert!(error(&property("ex:p: {}\n      ex:p: {}")).contains("duplicated key"));
    }
}

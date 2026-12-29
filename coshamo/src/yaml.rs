//! The YAML syntax of CoShaMo.

use crate::facet::exact_length;
use crate::{
    Annotations, Bound, Cardinality, CoShaMo, CoShaMoError, Facet, Literal, NonAsserted, Path, Pattern, Property,
    ReifierBlock, SetConstraint, Shape, ShapeLabel, Stem, TripleExpr, TripleTerm, TripleValue, Value, ValueConstraint,
};
use indexmap::IndexMap;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::Lang;
use rudof_rdf::rdf_core::vocabs::RdfsVocab;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::str::FromStr;
use yaml_rust2::yaml::Hash;
use yaml_rust2::{Yaml, YamlLoader};

type Result<T> = std::result::Result<T, CoShaMoError>;

const SET_CONSTRAINT_KEYS: [&str; 6] = [
    "uniqueLang",
    "equals",
    "disjoint",
    "subsetOf",
    "lessThan",
    "lessThanOrEquals",
];

/// The constraints on the triples of a property.
const TRIPLE_KEYS: [&str; 2] = ["reifiers", "triple"];

const ANNOTATION_KEYS: [&str; 3] = ["label", "comment", "annotations"];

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
        check_keys(root, &["prefixes", "start", "shapes"], "the document")?;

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
        let start = root.get(&Yaml::String("start".to_owned())).map(|start| match start {
            Yaml::Hash(_) => read_shape(start, "start", &prefixmap).map(ValueConstraint::from),
            _ => resolve_label(string(start, "start")?, &prefixmap).map(ValueConstraint::Ref),
        });
        Ok(coshamo.with_start(start.transpose()?).with_prefixmap(prefixmap))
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
        // Only prefixes are used: the YAML syntax has no base IRI
        let names = self.prefixmap().clone().without_rich_qualifying().with_base(None);
        match self.start() {
            None => {},
            Some(ValueConstraint::Ref(label)) => writeln!(out, "start: {}", write_label(label, &names))?,
            Some(ValueConstraint::Shape(shape)) => writeln!(out, "start: {}", write_nested_shape(shape, &names))?,
            Some(start) => writeln!(out, "start: {}", flow_mapping(&constraint_fields(start, &names)))?,
        }
        if self.shapes().is_empty() {
            return writeln!(out, "shapes: {{}}");
        }
        writeln!(out, "shapes:")?;
        for (shape_label, shape) in self.shapes() {
            if *shape == Shape::default() && shape.annotations().is_empty() {
                writeln!(out, "  {}: {{}}", write_label(shape_label, &names))?;
                continue;
            }
            writeln!(out, "  {}:", write_label(shape_label, &names))?;
            for field in annotation_fields(shape.annotations(), &names) {
                writeln!(out, "    {field}")?;
            }
            if !shape.extends().is_empty() {
                writeln!(out, "    {}", write_extends(shape, &names))?;
            }
            if !shape.target_classes().is_empty() {
                let classes = shape.target_classes().iter().map(|c| scalar(&names.qualify(c)));
                writeln!(out, "    targetClass: {}", one_or_many(classes.collect()))?;
            }
            if let Some(closed) = write_closed(shape) {
                writeln!(out, "    {closed}")?;
            }
            let (before, after) = split_constraint(shape, &names);
            for field in before {
                writeln!(out, "    {field}")?;
            }
            if !shape.properties().is_empty() {
                writeln!(out, "    properties:")?;
                for (path, property) in shape.properties() {
                    writeln!(out, "      {}", write_property(path, property, &names))?;
                }
            }
            if let Some(order) = write_order(shape, &names) {
                writeln!(out, "    {order}")?;
            }
            if !shape.expressions().is_empty() {
                writeln!(out, "    expressions:")?;
                for expression in shape.expressions() {
                    writeln!(out, "      - {}", write_triple_expr(expression, &names))?;
                }
            }
            for field in after {
                writeln!(out, "    {field}")?;
            }
        }
        Ok(())
    }
}

fn write_closed(shape: &Shape) -> Option<String> {
    let closed = match (shape.closed(), shape.closed_non_asserted()) {
        (false, false) => return None,
        (true, false) => "true",
        (false, true) => "nonAsserted",
        (true, true) => "all",
    };
    Some(format!("closed: {closed}"))
}

fn write_label(label: &ShapeLabel, names: &PrefixMap) -> String {
    match label {
        ShapeLabel::Iri(iri) => scalar(&names.qualify(iri)),
        ShapeLabel::BNode(id) => scalar(&format!("_:{id}")),
    }
}

/// The fields of the constraint before and after the properties. They are all before if the same key
/// is in both parts.
fn split_constraint(shape: &Shape, names: &PrefixMap) -> (Vec<String>, Vec<String>) {
    let conjuncts: Vec<_> = shape.constraint().conjuncts().into_iter().cloned().collect();
    let (before, after) = conjuncts.split_at(shape.position().min(conjuncts.len()));
    let fields = |part: &[ValueConstraint]| constraint_fields(&ValueConstraint::and(part.to_vec()), names);
    let (before, after) = (fields(before), fields(after));
    let key = |field: &String| field.split(':').next().map(str::to_owned);
    if before.iter().any(|b| after.iter().any(|a| key(a) == key(b))) {
        return (constraint_fields(shape.constraint(), names), Vec::new());
    }
    (before, after)
}

/// The paths of the members, if the order is not first the properties and then the expressions.
fn write_order(shape: &Shape, names: &PrefixMap) -> Option<String> {
    let members = shape.members();
    let is_property = |member: &TripleExpr| matches!(member, TripleExpr::Property(..));
    if members.iter().skip_while(|m| is_property(m)).all(|m| !is_property(m)) {
        return None;
    }
    let mut paths: Vec<String> = Vec::new();
    for (path, _) in members.iter().flat_map(TripleExpr::properties) {
        let path = write_path(path, names);
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    Some(format!("order: [{}]", paths.join(", ")))
}

fn write_extends(shape: &Shape, names: &PrefixMap) -> String {
    let labels = shape.extends().iter().map(|label| write_label(label, names));
    format!("extends: {}", one_or_many(labels.collect()))
}

/// The fields `label`, `comment` and `annotations`.
fn annotation_fields(annotations: &Annotations, names: &PrefixMap) -> Vec<String> {
    let mut fields = Vec::new();
    for (key, predicate) in text_annotations() {
        let texts: Vec<_> = annotations
            .values(&predicate)
            .map(|v| write_annotation(v, names))
            .collect();
        if !texts.is_empty() {
            fields.push(format!("{key}: {}", one_or_many(texts)));
        }
    }
    let others = annotations
        .predicates()
        .filter(|p| !text_annotations().iter().any(|(_, text)| text == *p))
        .map(|p| {
            let values = annotations.values(p).map(|value| write_value(value, names));
            format!("{}: {}", scalar(&names.qualify(p)), one_or_many(values.collect()))
        });
    let others: Vec<_> = others.collect();
    if !others.is_empty() {
        fields.push(format!("annotations: {}", flow_mapping(&others)));
    }
    fields
}

/// The keys of the annotations that are usually a text.
fn text_annotations() -> [(&'static str, IriS); 2] {
    [
        ("label", RdfsVocab::rdfs_label()),
        ("comment", RdfsVocab::rdfs_comment()),
    ]
}

/// A string is a text. Other values are as in Turtle, for example `'"Name"@en'` or `<http://a.org>`.
fn write_annotation(value: &Value, names: &PrefixMap) -> String {
    match value {
        Value::Iri(iri) => format!("<{iri}>"),
        Value::Literal(literal) if *literal == Literal::string(literal.lexical_form()) => {
            let text = literal.lexical_form();
            if text.starts_with(['"', '<']) || text.contains(char::is_control) {
                single_quoted(&literal.to_quoted_turtle(|iri| names.qualify(iri)))
            } else {
                scalar(text)
            }
        },
        Value::Literal(literal) => single_quoted(&literal.to_quoted_turtle(|iri| names.qualify(iri))),
        Value::TripleTerm(_) => write_value(value, names),
    }
}

fn read_annotations(fields: &Hash, name: &str, prefixmap: &PrefixMap) -> Result<Annotations> {
    let mut annotations = Annotations::new();
    for (key, predicate) in text_annotations() {
        let texts = fields.get(&Yaml::String(key.to_owned()));
        for text in texts
            .map(|texts| strings(texts, &format!("{key} of {name}")))
            .transpose()?
            .unwrap_or_default()
        {
            let value = if text.starts_with('"') {
                Value::Literal(Literal::from_turtle(text, |iri| resolve_iri(iri, prefixmap))?)
            } else if text.starts_with("<<(") {
                Value::parse(text, prefixmap)?
            } else if text.starts_with('<') {
                Value::Iri(resolve_iri(text, prefixmap)?)
            } else {
                Value::Literal(Literal::string(text))
            };
            annotations.add(predicate.clone(), value);
        }
    }
    for (predicate, values) in entries(fields, "annotations")? {
        let predicate = resolve_iri(string(predicate, "an annotation")?, prefixmap)?;
        for value in one_or_more(values) {
            annotations.add(predicate.clone(), read_value(value, prefixmap)?);
        }
    }
    Ok(annotations)
}

/// `ex:p: { nodeKind: IRI, card: 0..1 }`
fn write_property(path: &Path, property: &Property, names: &PrefixMap) -> String {
    let mut fields = constraint_fields(property.value(), names);
    match property.reifiers() {
        Some(blocks) if blocks.is_empty() => {},
        Some(blocks) => {
            let blocks = blocks.iter().map(|block| {
                let mut fields = constraint_fields(&block.reifier, names);
                if block.cardinality != Cardinality::ONE {
                    fields.push(format!("card: {}", block.cardinality));
                }
                flow_mapping(&fields)
            });
            fields.push(format!("reifiers: {}", one_or_many(blocks.collect())));
        },
        None => {
            let triple = constraint_fields(property.triple(), names);
            fields.push(format!("triple: {}", flow_mapping(&triple)));
        },
    }
    if property.cardinality() != Cardinality::ONE {
        fields.push(format!("card: {}", property.cardinality()));
    }
    fields.extend(set_constraint_fields(property.set_constraints(), names));
    fields.extend(annotation_fields(property.annotations(), names));
    format!("{}: {}", write_path(path, names), flow_mapping(&fields))
}

fn write_path(path: &Path, names: &PrefixMap) -> String {
    let text = path.to_sparql(&|predicate| names.qualify(predicate));
    match path {
        // A plain scalar can have spaces
        Path::NonAsserted(NonAsserted::Predicate(_) | NonAsserted::Inverse(_)) if is_plain(&text.replace(' ', "")) => {
            text
        },
        _ => scalar(&text),
    }
}

/// `uniqueLang: true` and `equals: ex:q`
fn set_constraint_fields(constraints: &BTreeSet<SetConstraint>, names: &PrefixMap) -> Vec<String> {
    let mut fields: IndexMap<&str, Vec<String>> = IndexMap::new();
    for constraint in constraints {
        let value = constraint
            .path()
            .map_or_else(|| "true".to_owned(), |path| write_path(&path, names));
        fields.entry(constraint.name()).or_default().push(value);
    }
    let fields = fields.into_iter();
    fields
        .map(|(key, values)| format!("{key}: {}", one_or_many(values)))
        .collect()
}

/// `{ eachOf: [{ ex:p: {} }, { ex:p: { nodeKind: IRI } }] }`, or `{ ex:p: {}, ex:q: {} }` if no
/// predicate is repeated.
fn write_triple_expr(expression: &TripleExpr, names: &PrefixMap) -> String {
    let (key, members, cardinality) = match expression {
        TripleExpr::Property(path, property) => {
            return flow_mapping(&[write_property(path, property, names)]);
        },
        TripleExpr::EachOf(members, cardinality) => ("eachOf", members, *cardinality),
        TripleExpr::OneOf(members, cardinality) => ("oneOf", members, *cardinality),
    };
    let properties = members.iter().filter_map(|member| match member {
        TripleExpr::Property(path, property) => Some((path, write_property(path, property, names))),
        _ => None,
    });
    let properties: IndexMap<_, _> = properties.collect();
    let mut fields: Vec<String> = if key == "eachOf" && !members.is_empty() && properties.len() == members.len() {
        properties.into_values().collect()
    } else {
        let members: Vec<_> = members.iter().map(|e| write_triple_expr(e, names)).collect();
        vec![format!("{key}: [{}]", members.join(", "))]
    };
    if cardinality != Cardinality::ONE {
        fields.push(format!("card: {cardinality}"));
    }
    flow_mapping(&fields)
}

/// The fields that represent a constraint, for example `nodeKind: IRI`.
fn constraint_fields(constraint: &ValueConstraint, names: &PrefixMap) -> Vec<String> {
    let mapping = |constraint| flow_mapping(&constraint_fields(constraint, names));
    let list = |items: Vec<String>| format!("[{}]", items.join(", "));
    let mut fields: Vec<(&str, Vec<String>)> = Vec::new();
    let conjuncts = constraint.conjuncts();
    let length = exact_length(&conjuncts);
    // A mapping cannot have the key `or` twice
    let has_one_or = conjuncts.iter().filter(|c| matches!(c, ValueConstraint::Or(_))).count() == 1;
    fields.extend(length.map(|n| ("length", vec![n.to_string()])));
    for conjunct in conjuncts {
        let (key, value) = match conjunct {
            ValueConstraint::Values(values) => (
                "values",
                list(values.iter().map(|value| write_value(value, names)).collect()),
            ),
            ValueConstraint::Stem(Stem::Iri(iri)) => ("iriStem", scalar(&names.qualify(iri))),
            ValueConstraint::Stem(Stem::Literal(text)) => ("literalStem", write_text(text)),
            ValueConstraint::Stem(Stem::Language(lang)) => ("languageStem", scalar(lang.as_str())),
            ValueConstraint::Language(lang) => ("language", scalar(lang.as_str())),
            ValueConstraint::Datatype(iri) => ("datatype", scalar(&names.qualify(iri))),
            ValueConstraint::NodeKind(nk) => ("nodeKind", nk.to_string()),
            ValueConstraint::Class(iri) => ("class", scalar(&names.qualify(iri))),
            ValueConstraint::Ref(label) => ("shape", write_label(label, names)),
            ValueConstraint::Shape(shape) => ("shape", write_nested_shape(shape, names)),
            ValueConstraint::Facet(Facet::MinLength(_) | Facet::MaxLength(_)) if length.is_some() => continue,
            ValueConstraint::Facet(facet) => write_facet(facet, names),
            ValueConstraint::Not(constraint) => ("not", mapping(constraint)),
            ValueConstraint::Or(constraints) => {
                let or = list(constraints.iter().map(mapping).collect());
                if has_one_or {
                    ("or", or)
                } else {
                    ("and", format!("{{ or: {or} }}"))
                }
            },
            ValueConstraint::Direction(direction) => ("direction", direction.to_string()),
            ValueConstraint::TripleTerm(triple_term) => ("tripleTerm", write_triple_term(triple_term, names)),
            ValueConstraint::Any | ValueConstraint::And(_) => continue,
        };
        match fields.iter_mut().find(|(k, _)| *k == key) {
            Some((_, values)) => values.push(value),
            None => fields.push((key, vec![value])),
        }
    }
    let fields = fields.into_iter();
    fields
        .map(|(key, values)| format!("{key}: {}", one_or_many(values)))
        .collect()
}

/// `{ subject: { nodeKind: IRI }, predicate: ex:p, asserted: true }`
fn write_triple_term(triple_term: &TripleTerm, names: &PrefixMap) -> String {
    let mut fields = Vec::new();
    for (key, part) in ["subject", "predicate", "object"].iter().zip(triple_term.parts()) {
        match part {
            ValueConstraint::Any => {},
            ValueConstraint::Values(values) if *key == "predicate" && !values.is_empty() => {
                let values = values.iter().map(|value| write_value(value, names));
                fields.push(format!("{key}: {}", one_or_many(values.collect())));
            },
            part => fields.push(format!("{key}: {}", flow_mapping(&constraint_fields(part, names)))),
        }
    }
    fields.extend(triple_term.asserted.map(|asserted| format!("asserted: {asserted}")));
    flow_mapping(&fields)
}

fn read_triple_term(yaml: &Yaml, name: &str, prefixmap: &PrefixMap) -> Result<ValueConstraint> {
    let context = format!("a triple term of {name}");
    let Some(fields) = optional_mapping(yaml, &context)? else {
        return Ok(TripleTerm::default().into());
    };
    let mut triple_term = TripleTerm::default();
    for (key, value) in fields {
        let constraint = || match optional_mapping(value, &context)? {
            Some(fields) => read_constraint(fields, &[], name, prefixmap),
            None => Ok(ValueConstraint::Any),
        };
        match string(key, "a key")? {
            "subject" => triple_term.subject = constraint()?,
            "object" => triple_term.object = constraint()?,
            "predicate" => {
                triple_term.predicate = match value {
                    Yaml::Hash(_) | Yaml::Null => constraint()?,
                    _ => {
                        let values = one_or_more(value).iter().map(|value| read_value(value, prefixmap));
                        ValueConstraint::Values(values.collect::<Result<_>>()?)
                    },
                }
            },
            "asserted" => {
                let asserted = value
                    .as_bool()
                    .ok_or_else(|| CoShaMoError::invalid_document(format!("asserted is not a boolean in {context}")))?;
                triple_term.asserted = Some(asserted);
            },
            other => return Err(unknown_key(other, &context)),
        }
    }
    Ok(triple_term.into())
}

fn write_facet(facet: &Facet, names: &PrefixMap) -> (&'static str, String) {
    let bound = |bound: &Bound| write_literal(bound.literal(), names);
    match facet {
        Facet::MinLength(n) => ("minLength", n.to_string()),
        Facet::MaxLength(n) => ("maxLength", n.to_string()),
        Facet::Pattern(pattern) => {
            let regex = write_text(pattern.regex());
            let pattern = match pattern.flags() {
                Some(flags) => format!("{{ regex: {regex}, flags: {} }}", scalar(flags)),
                None => regex,
            };
            ("pattern", pattern)
        },
        Facet::MinInclusive(b) => ("minInclusive", bound(b)),
        Facet::MinExclusive(b) => ("minExclusive", bound(b)),
        Facet::MaxInclusive(b) => ("maxInclusive", bound(b)),
        Facet::MaxExclusive(b) => ("maxExclusive", bound(b)),
        Facet::TotalDigits(n) => ("totalDigits", n.to_string()),
        Facet::FractionDigits(n) => ("fractionDigits", n.to_string()),
    }
}

/// With single quotes, a regular expression needs no escapes, but YAML changes the line breaks.
fn write_text(text: &str) -> String {
    if !text.contains(char::is_control) {
        return single_quoted(text);
    }
    let escape = |c: char| match c {
        '"' | '\\' => format!("\\{c}"),
        '\n' => "\\n".to_owned(),
        c if c.is_control() => format!("\\u{:04X}", u32::from(c)),
        c => c.to_string(),
    };
    format!("\"{}\"", text.chars().map(escape).collect::<String>())
}

fn write_nested_shape(shape: &Shape, names: &PrefixMap) -> String {
    let mut fields = Vec::new();
    fields.extend(write_closed(shape));
    if !shape.extends().is_empty() {
        fields.push(write_extends(shape, names));
    }
    fields.extend(constraint_fields(shape.constraint(), names));
    if !shape.properties().is_empty() {
        let properties = shape.properties().iter();
        let properties: Vec<_> = properties
            .map(|(p, property)| write_property(p, property, names))
            .collect();
        fields.push(format!("properties: {}", flow_mapping(&properties)));
    }
    fields.extend(write_order(shape, names));
    if !shape.expressions().is_empty() {
        let expressions = shape.expressions().iter().map(|e| write_triple_expr(e, names));
        let expressions: Vec<_> = expressions.collect();
        fields.push(format!("expressions: [{}]", expressions.join(", ")));
    }
    flow_mapping(&fields)
}

fn flow_mapping(fields: &[String]) -> String {
    if fields.is_empty() {
        "{}".to_owned()
    } else {
        format!("{{ {} }}", fields.join(", "))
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
    if let Some(closed) = fields.get(&Yaml::String("closed".to_owned())) {
        let (asserted, non_asserted) = match (closed.as_bool(), closed.as_str()) {
            (Some(closed), _) => (closed, false),
            (_, Some("nonAsserted")) => (false, true),
            (_, Some("all")) => (true, true),
            _ => {
                return Err(CoShaMoError::invalid_document(format!(
                    "closed is not a boolean, nonAsserted or all in {label}"
                )));
            },
        };
        shape = shape.with_closed(asserted).with_closed_non_asserted(non_asserted);
    }
    if let Some(classes) = fields.get(&Yaml::String("targetClass".to_owned())) {
        let classes = strings(classes, "targetClass")?;
        let classes = classes.into_iter().map(|class| resolve_iri(class, prefixmap));
        shape = shape.with_target_classes(classes.collect::<Result<Vec<_>>>()?);
    }
    if let Some(labels) = fields.get(&Yaml::String("extends".to_owned())) {
        let labels = strings(labels, "extends")?.into_iter();
        let labels = labels.map(|label| resolve_label(label, prefixmap));
        shape = shape.with_extends(labels.collect::<Result<Vec<_>>>()?);
    }
    let annotations = read_annotations(fields, label, prefixmap)?;
    for (predicate, property) in entries(fields, "properties")? {
        let name = string(predicate, "a predicate")?;
        let property = read_property(property, name, prefixmap)?;
        if shape.add_property(resolve_path(name, prefixmap)?, property).is_some() {
            return Err(CoShaMoError::invalid_document(format!(
                "the predicate {name} appears twice in the shape {label}"
            )));
        }
    }
    if let Some(expressions) = fields.get(&Yaml::String("expressions".to_owned())) {
        for expression in list(expressions, "expressions", label)? {
            shape.add_triple_expr(read_triple_expr(expression, label, prefixmap)?);
        }
    }
    if let Some(order) = fields.get(&Yaml::String("order".to_owned())) {
        let paths = strings(order, "order")?.into_iter();
        let paths = paths.map(|path| resolve_path(path, prefixmap));
        shape.sort_properties(&paths.collect::<Result<Vec<_>>>()?);
    }
    let other_keys = ["targetClass", "closed", "extends", "properties", "expressions", "order"];
    let other_keys = [other_keys.as_slice(), ANNOTATION_KEYS.as_slice()].concat();
    let constraint = read_constraint(fields, &other_keys, label, prefixmap)?;
    if constraint.is_any() {
        return Ok(shape.with_annotations(annotations));
    }
    let is_member = |(key, _): &(&Yaml, &Yaml)| !matches!(key.as_str(), Some("properties" | "expressions"));
    let before: Hash = fields
        .iter()
        .take_while(is_member)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let position = read_constraint(&before, &other_keys, label, prefixmap)?
        .conjuncts()
        .len();
    let target_classes = shape.target_classes().clone();
    let shape = ValueConstraint::from(shape.with_constraint(constraint).with_position(position));
    Ok(Shape::from(shape)
        .with_target_classes(target_classes)
        .with_annotations(annotations))
}

fn read_property(yaml: &Yaml, name: &str, prefixmap: &PrefixMap) -> Result<Property> {
    let Some(fields) = optional_mapping(yaml, name)? else {
        return Ok(Property::default());
    };
    let other_keys = [
        ["card"].as_slice(),
        &TRIPLE_KEYS,
        &SET_CONSTRAINT_KEYS,
        &ANNOTATION_KEYS,
    ]
    .concat();
    let mut property = Property::new(
        read_constraint(fields, &other_keys, name, prefixmap)?,
        read_cardinality(fields)?,
    );
    if let Some(triple) = fields.get(&Yaml::String("triple".to_owned())) {
        let triple = mapping(triple, &format!("triple of {name}"))?;
        property = property.with_triple(read_constraint(triple, &[], name, prefixmap)?);
    }
    if let Some(blocks) = fields.get(&Yaml::String("reifiers".to_owned())) {
        let blocks = one_or_more(blocks).iter().map(|block| {
            let context = format!("a block of reifiers of {name}");
            let Some(fields) = optional_mapping(block, &context)? else {
                return Ok(ReifierBlock::default());
            };
            Ok(ReifierBlock {
                reifier: read_constraint(fields, &["card"], &context, prefixmap)?,
                cardinality: read_cardinality(fields)?,
            })
        });
        property = property.with_reifiers(blocks.collect::<Result<Vec<_>>>()?);
    }
    Ok(property
        .with_set_constraints(read_set_constraints(fields, name, prefixmap)?)
        .with_annotations(read_annotations(fields, name, prefixmap)?))
}

fn read_set_constraints(fields: &Hash, name: &str, prefixmap: &PrefixMap) -> Result<Vec<SetConstraint>> {
    let mut constraints = Vec::new();
    for (key, value) in fields {
        let key = string(key, "a key")?;
        let mut add = |constraint: fn(IriS) -> SetConstraint| {
            for predicate in strings(value, key)? {
                let Path::Predicate(predicate) = resolve_path(predicate, prefixmap)? else {
                    return Err(CoShaMoError::invalid_document(format!(
                        "{key} needs a predicate, found '{predicate}' in {name}"
                    )));
                };
                constraints.push(constraint(predicate));
            }
            Ok::<_, CoShaMoError>(())
        };
        match key {
            "uniqueLang" => {
                let unique = value
                    .as_bool()
                    .ok_or_else(|| CoShaMoError::invalid_document(format!("uniqueLang is not a boolean in {name}")))?;
                constraints.extend(unique.then_some(SetConstraint::UniqueLang));
            },
            "equals" => add(SetConstraint::Equals)?,
            "disjoint" => add(SetConstraint::Disjoint)?,
            "lessThan" => add(SetConstraint::LessThan)?,
            "lessThanOrEquals" => add(SetConstraint::LessThanOrEquals)?,
            "subsetOf" => {
                for path in strings(value, key)? {
                    constraints.push(SetConstraint::SubsetOf(resolve_path(path, prefixmap)?));
                }
            },
            _ => {},
        }
    }
    Ok(constraints)
}

fn read_cardinality(fields: &Hash) -> Result<Cardinality> {
    match fields.get(&Yaml::String("card".to_owned())) {
        None => Ok(Cardinality::ONE),
        Some(Yaml::Integer(n)) => n.to_string().parse(),
        Some(card) => string(card, "card")?.parse(),
    }
}

/// Reads a mapping with predicates, `eachOf` or `oneOf`, and `card`.
fn read_triple_expr(yaml: &Yaml, shape: &str, prefixmap: &PrefixMap) -> Result<TripleExpr> {
    let context = format!("a triple expression of {shape}");
    let fields = mapping(yaml, &context)?;
    let mut members = Vec::new();
    for (key, value) in fields {
        let read_members = |key: &str| {
            let members = list(value, key, &context)?;
            if members.is_empty() {
                return Err(CoShaMoError::invalid_document(format!("{key} is empty in {context}")));
            }
            members
                .iter()
                .map(|e| read_triple_expr(e, shape, prefixmap))
                .collect::<Result<Vec<_>>>()
        };
        match string(key, "a key")? {
            "card" => {},
            "eachOf" => members.push(TripleExpr::each_of(read_members("eachOf")?, Cardinality::ONE)),
            "oneOf" => members.push(TripleExpr::one_of(read_members("oneOf")?, Cardinality::ONE)),
            name if name.contains(':') || name.starts_with(NonAsserted::KEYWORD) => {
                let property = read_property(value, name, prefixmap)?;
                if let Some(constraint) = property.set_constraints().first() {
                    return Err(CoShaMoError::invalid_document(format!(
                        "{} is in {context}, but it can only be in properties",
                        constraint.name()
                    )));
                }
                members.push(TripleExpr::Property(resolve_path(name, prefixmap)?, property));
            },
            other => return Err(unknown_key(other, &context)),
        }
    }
    if members.is_empty() {
        return Err(CoShaMoError::invalid_document(format!("{context} is empty")));
    }
    let cardinality = read_cardinality(fields)?;
    Ok(match members.as_slice() {
        [TripleExpr::OneOf(alternatives, Cardinality::ONE)] => TripleExpr::one_of(alternatives.clone(), cardinality),
        _ => TripleExpr::each_of(members, cardinality),
    })
}

/// Reads the keys of a constraint. `other_keys` are the keys that the caller reads.
fn read_constraint(fields: &Hash, other_keys: &[&str], name: &str, prefixmap: &PrefixMap) -> Result<ValueConstraint> {
    let read_item = |item: &Yaml, key: &str| match optional_mapping(item, &format!("an item of {key} in {name}"))? {
        Some(fields) => read_constraint(fields, &[], name, prefixmap),
        None => Ok(ValueConstraint::Any),
    };
    let read_items = |items: &Yaml, key: &str| {
        list(items, key, name)?
            .iter()
            .map(|item| read_item(item, key))
            .collect::<Result<Vec<_>>>()
    };
    let read_bounds = |bounds: &Yaml, key: &str, facet: fn(Bound) -> Facet| {
        let bounds = one_or_more(bounds)
            .iter()
            .map(|bound| match read_value(bound, prefixmap)? {
                Value::Literal(literal) => Ok(facet(Bound::new(literal)).into()),
                Value::Iri(_) | Value::TripleTerm(_) => Err(CoShaMoError::invalid_document(format!(
                    "{key} is not a literal in {name}"
                ))),
            });
        bounds.collect::<Result<Vec<ValueConstraint>>>()
    };
    let mut values = Vec::new();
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
                for shape in one_or_more(value) {
                    values.push(match shape {
                        Yaml::Hash(fields) => {
                            for key in ["targetClass"].iter().chain(&ANNOTATION_KEYS) {
                                if fields.contains_key(&Yaml::String((*key).to_owned())) {
                                    return Err(unknown_key(key, &format!("a nested shape of {name}")));
                                }
                            }
                            read_shape(shape, name, prefixmap)?.into()
                        },
                        _ => ValueConstraint::Ref(resolve_label(string(shape, "shape")?, prefixmap)?),
                    });
                }
            },
            "values" => {
                let set = one_or_more(value).iter().map(|value| read_value(value, prefixmap));
                values.push(ValueConstraint::Values(set.collect::<Result<_>>()?));
            },
            "iriStem" => {
                for stem in strings(value, "iriStem")? {
                    values.push(Stem::Iri(resolve_iri(stem, prefixmap)?).into());
                }
            },
            "literalStem" => {
                for stem in strings(value, "literalStem")? {
                    values.push(Stem::Literal(stem.to_owned()).into());
                }
            },
            "languageStem" => {
                for lang in strings(value, "languageStem")? {
                    values.push(Stem::Language(read_lang(lang, name)?).into());
                }
            },
            "language" => {
                for lang in strings(value, "language")? {
                    values.push(ValueConstraint::Language(read_lang(lang, name)?));
                }
            },
            "direction" => {
                for direction in strings(value, "direction")? {
                    let direction = direction
                        .parse()
                        .map_err(|e| CoShaMoError::invalid_document(format!("{e} in {name}")))?;
                    values.push(ValueConstraint::Direction(direction));
                }
            },
            "tripleTerm" => {
                for triple_term in one_or_more(value) {
                    values.push(read_triple_term(triple_term, name, prefixmap)?);
                }
            },
            "length" => {
                let n = read_length(value, "length", name)?;
                values.extend([Facet::MinLength(n), Facet::MaxLength(n)].map(ValueConstraint::Facet));
            },
            "minLength" => values.push(Facet::MinLength(read_length(value, "minLength", name)?).into()),
            "maxLength" => values.push(Facet::MaxLength(read_length(value, "maxLength", name)?).into()),
            "totalDigits" => values.push(Facet::TotalDigits(read_length(value, "totalDigits", name)?).into()),
            "fractionDigits" => values.push(Facet::FractionDigits(read_length(value, "fractionDigits", name)?).into()),
            "pattern" => {
                for pattern in one_or_more(value) {
                    values.push(Facet::Pattern(read_pattern(pattern, name)?).into());
                }
            },
            "minInclusive" => values.extend(read_bounds(value, "minInclusive", Facet::MinInclusive)?),
            "minExclusive" => values.extend(read_bounds(value, "minExclusive", Facet::MinExclusive)?),
            "maxInclusive" => values.extend(read_bounds(value, "maxInclusive", Facet::MaxInclusive)?),
            "maxExclusive" => values.extend(read_bounds(value, "maxExclusive", Facet::MaxExclusive)?),
            "or" => values.push(ValueConstraint::or(read_items(value, "or")?)),
            "and" => values.push(ValueConstraint::and_as_written(read_items(value, "and")?)),
            "not" => {
                for item in one_or_more(value) {
                    values.push(read_item(item, "not")?.negate());
                }
            },
            other if other_keys.contains(&other) => {},
            other => return Err(unknown_key(other, name)),
        }
    }
    Ok(ValueConstraint::and(values))
}

fn read_lang(lang: &str, name: &str) -> Result<Lang> {
    Lang::new(lang).map_err(|e| CoShaMoError::invalid_document(format!("invalid language in {name}: {e}")))
}

fn read_length(yaml: &Yaml, key: &str, name: &str) -> Result<u32> {
    let length = yaml.as_i64().and_then(|n| u32::try_from(n).ok());
    length.ok_or_else(|| CoShaMoError::invalid_document(format!("{key} is not a length in {name}")))
}

/// Reads `a.*b` or `{ regex: a.*b, flags: i }`
fn read_pattern(yaml: &Yaml, name: &str) -> Result<Pattern> {
    let Some(fields) = yaml.as_hash() else {
        return Pattern::new(string(yaml, "pattern")?, "");
    };
    let context = format!("the pattern of {name}");
    check_keys(fields, &["regex", "flags"], &context)?;
    let field = |key: &str| {
        let value = fields.get(&Yaml::String(key.to_owned()));
        value.map(|value| string(value, key)).transpose()
    };
    let regex = field("regex")?.ok_or_else(|| CoShaMoError::invalid_document(format!("no regex in {context}")))?;
    Pattern::new(regex, field("flags")?.unwrap_or_default())
}

/// Reads a value of a value set: an IRI, a number, a boolean, or a string with a literal that has
/// double quotes, as in Turtle.
fn read_value(yaml: &Yaml, prefixmap: &PrefixMap) -> Result<Value> {
    let bare = match yaml {
        Yaml::Integer(n) => n.to_string(),
        Yaml::Boolean(b) => b.to_string(),
        Yaml::Real(n) => n.clone(),
        _ => {
            let source = string(yaml, "a value")?;
            return if source.starts_with('"') {
                let literal = Literal::from_turtle(source, |iri| resolve_iri(iri, prefixmap))?;
                Ok(Value::Literal(literal))
            } else if source.starts_with("<<(") {
                Value::parse(source, prefixmap)
            } else {
                Ok(Value::Iri(resolve_iri(source, prefixmap)?))
            };
        },
    };
    let datatype = Literal::bare_datatype(&bare)
        .ok_or_else(|| CoShaMoError::invalid_document(format!("{bare} is not a number of Turtle")))?;
    Ok(Value::Literal(Literal::new(bare, datatype)))
}

impl Path {
    /// Reads a path with the syntax of SPARQL, such as `ex:p`, `^ex:p` or `ex:p/<http://e.org/q>*`.
    pub fn parse(source: &str, prefixmap: &PrefixMap) -> Result<Self> {
        resolve_path(source, prefixmap)
    }
}

impl Value {
    /// Reads `ex:v`, `<iri>`, a literal, or a triple term `<<( ex:s ex:p ex:o )>>` as in Turtle.
    pub fn parse(source: &str, prefixmap: &PrefixMap) -> Result<Self> {
        if let Some(parts) = source.strip_prefix("<<(") {
            let invalid = || CoShaMoError::invalid_document(format!("invalid triple term {source}"));
            let parts = parts.strip_suffix(")>>").ok_or_else(invalid)?.trim();
            // An IRI has no spaces, and the object is the rest
            let (subject, parts) = parts.split_once(char::is_whitespace).ok_or_else(invalid)?;
            let (predicate, object) = parts.trim_start().split_once(char::is_whitespace).ok_or_else(invalid)?;
            return Ok(Value::from(TripleValue {
                subject: resolve_iri(subject, prefixmap)?,
                predicate: resolve_iri(predicate, prefixmap)?,
                object: Value::parse(object.trim_start(), prefixmap)?,
            }));
        }
        if source.starts_with('"') {
            let literal = Literal::from_turtle(source, |iri| resolve_iri(iri, prefixmap))?;
            return Ok(Value::Literal(literal));
        }
        match Literal::bare_datatype(source) {
            Some(datatype) => Ok(Value::Literal(Literal::new(source, datatype))),
            None => Ok(Value::Iri(resolve_iri(source, prefixmap)?)),
        }
    }
}

fn write_value(value: &Value, names: &PrefixMap) -> String {
    match value {
        Value::Iri(iri) => scalar(&names.qualify(iri)),
        Value::Literal(literal) => write_literal(literal, names),
        Value::TripleTerm(_) => single_quoted(&value.to_turtle(&|iri| names.qualify(iri))),
    }
}

fn write_literal(literal: &Literal, names: &PrefixMap) -> String {
    let turtle = literal.to_turtle(|iri| names.qualify(iri));
    if turtle.starts_with('"') {
        return single_quoted(&turtle);
    }
    // YAML can read a number in another way, for example 01 as 1
    match YamlLoader::load_from_str(&turtle)
        .ok()
        .and_then(|docs| docs.into_iter().next())
    {
        Some(yaml) if read_value(&yaml, names).ok() == Some(Value::Literal(literal.clone())) => turtle,
        _ => single_quoted(&format!("\"{turtle}\"^^{}", names.qualify(literal.datatype()))),
    }
}

fn single_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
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

fn list<'a>(yaml: &'a Yaml, key: &str, context: &str) -> Result<&'a [Yaml]> {
    match yaml {
        Yaml::Array(items) => Ok(items),
        _ => Err(CoShaMoError::invalid_document(format!(
            "{key} is not a list in {context}"
        ))),
    }
}

/// The items of a list, or the value itself if it is not a list.
fn one_or_more(yaml: &Yaml) -> &[Yaml] {
    match yaml {
        Yaml::Array(items) => items,
        _ => std::slice::from_ref(yaml),
    }
}

/// A string or a list of strings.
fn strings<'a>(yaml: &'a Yaml, context: &str) -> Result<Vec<&'a str>> {
    one_or_more(yaml).iter().map(|item| string(item, context)).collect()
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

/// `ex:p`, `^ex:p` for an inverse path, or a path such as `ex:p/ex:q*`
fn resolve_path(name: &str, prefixmap: &PrefixMap) -> Result<Path> {
    Path::from_sparql(name, &|predicate| resolve_iri(predicate, prefixmap))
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
/// True if the text needs no quotes, and it has a prefix or an IRI.
fn is_plain(s: &str) -> bool {
    let plain_start = |c: char| c.is_alphanumeric() || matches!(c, '_' | '<' | '^');
    let plain_char = |c: char| c.is_alphanumeric() || "_-.:/#<>~%?=&+@!$*;()^".contains(c);
    s.contains(':') && s.starts_with(plain_start) && !s.ends_with(':') && s.chars().all(plain_char)
}

fn scalar(s: &str) -> String {
    let is_word = !s.is_empty()
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_alphanumeric())
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "y" | "n" | "inf" | "nan" | "infinity"
        );
    if is_plain(s) || is_word {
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

    #[test]
    fn predicates_with_the_characters_of_a_path_are_iris() {
        let source = "prefixes: { ex: http://e.org/ }
shapes: { ex:S: { properties: { <http://e.org/a/b>: {}, '<http://e.org/c>|<http://e.org/d(1)>': {} } } }";
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        let yaml = coshamo.to_yaml();
        assert!(yaml.contains("<http://e.org/a/b>:"), "{yaml}");
        assert!(yaml.contains("ex:c|<http://e.org/d(1)>"), "{yaml}");
        assert_eq!(CoShaMo::from_yaml(&yaml).unwrap().shapes(), coshamo.shapes());
    }

    #[test]
    fn wrong_paths_and_set_constraints_are_errors() {
        for (property, expected) in [
            ("ex:p/: {}", "property path"),
            ("ex:p/q: {}", "Cannot resolve q"),
            ("'(ex:p': {}", "property path"),
            ("ex:p: { uniqueLang: 1 }", "uniqueLang is not a boolean"),
            ("ex:p: { equals: ex:q/ex:r }", "equals needs a predicate"),
        ] {
            let source =
                format!("prefixes: {{ ex: http://e.org/ }}\nshapes: {{ ex:S: {{ properties: {{ {property} }} }} }}");
            let error = CoShaMo::from_yaml(&source).expect_err(property).to_string();
            assert!(error.contains(expected), "{property}: {error}");
        }
        let group = "prefixes: { ex: http://e.org/ }\n\
            shapes: { ex:S: { expressions: [{ ex:p: { uniqueLang: true }, ex:q: {}, card: 0..1 }] } }";
        let error = CoShaMo::from_yaml(group).unwrap_err().to_string();
        assert!(
            error.contains("uniqueLang is in a triple expression of ex:S"),
            "{error}"
        );
    }

    #[test]
    fn values_have_the_syntax_of_turtle() {
        let mut names = PrefixMap::new();
        names.add_prefix("ex", iri("http://e.org/"));
        for text in [
            "ex:a",
            "<http://o.org/a>",
            "5",
            "5.0",
            "true",
            "\"5\"",
            "\"a\\n\"@en",
            "\"1\"^^ex:d",
            "\"a\"@ar--rtl",
            "<<( ex:a ex:p 1 )>>",
            "<<( ex:a ex:p <<( ex:b ex:q \"a b\"@en )>> )>>",
        ] {
            let value = Value::parse(text, &names).unwrap();
            assert_eq!(value.to_turtle(&|iri| names.qualify(iri)), text);
        }
        for text in [
            "<<( ex:a ex:p )>>",
            "<<( ex:a ex:p ex:o",
            "<<( \"a\" ex:p ex:o )>>",
            "\"a\"@en--up",
        ] {
            assert!(Value::parse(text, &names).is_err(), "{text}");
        }
        assert!(Value::parse("5a", &names).is_err());
        assert_eq!(
            Path::parse("^ex:p", &names).unwrap(),
            Path::from(iri("http://e.org/p")).inverse()
        );
    }

    #[test]
    fn languages_are_strings() {
        // YAML reads `no` as a boolean
        for lang in ["en-US", "no"] {
            let source = |lang: &str| format!("shapes: {{ <http://e.org/S>: {{ language: {lang} }} }}");
            let coshamo = CoShaMo::from_yaml(&source(&format!("'{lang}'"))).unwrap();
            let yaml = coshamo.to_yaml();
            assert!(yaml.contains(&format!("language: \"{lang}\"")), "{yaml}");
            assert_eq!(CoShaMo::from_yaml(&yaml).unwrap().shapes(), coshamo.shapes());
        }
        assert!(error("shapes: { <http://e.org/S>: { language: e_n } }").contains("invalid language"));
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
    fn writes_values() {
        let source = r#"prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:S:
    properties:
      ex:iris: { values: [ex:a, <http://other.org/b>] }
      ex:bare: { values: [true, 1.50, 1E0, -7] }
      ex:strings: { values: ['""', '"it''s \\ \"x\"\n"', '"true"', '"a"@en'] }
      ex:typed: { values: ['"1"^^xsd:boolean', '"3"^^xsd:byte', '"01"^^xsd:integer'] }
      ex:none: { values: [] }
      ex:both: { nodeKind: IRI, values: [ex:a], card: 0..1 }
"#;
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        assert_eq!(
            CoShaMo::from_yaml(&coshamo.to_yaml()).unwrap().shapes(),
            coshamo.shapes()
        );
        for value in [
            "[ex:a, <http://other.org/b>]",
            "1.50",
            "1E0",
            "-7",
            "'\"it''s \\\\ \\\"x\\\"\\n\"'",
            "'\"true\"'",
            "'\"a\"@en'",
            "'\"01\"^^xsd:integer'",
            "ex:none: { values: [] }",
            "ex:both: { nodeKind: IRI, values: [ex:a], card: 0..1 }",
        ] {
            assert!(coshamo.to_yaml().contains(value), "{value}: {}", coshamo.to_yaml());
        }
        let one = CoShaMo::from_yaml("shapes: { _:s: { properties: { <http://e.org/p>: { values: 1 } } } }").unwrap();
        assert!(one.to_yaml().contains("values: [1]"), "{}", one.to_yaml());
    }

    #[test]
    fn writes_triple_expressions() {
        let source = r"prefixes:
  ex: http://example.org/
shapes:
  ex:S:
    properties:
      ^<http://other.org/p>: { card: 0..1 }
      ex:stem: { iriStem: [ex:a, <http://other.org/a>], literalStem: 'it''s 1', languageStem: en, language: fr }
      ^ex:p: {}
      ex:p: { shape: { expressions: [{ oneOf: [{ ex:q: {} }, { ex:r: {} }], card: 0..2 }] } }
    expressions:
      - { ex:a: {}, ex:b: { card: 0..1 }, card: 0..* }
      - { eachOf: [{ ex:p: { nodeKind: IRI } }, { ex:p: { nodeKind: Literal, card: 1..* } }] }
      - { oneOf: [{ ex:c: {} }, { ex:d: {}, ex:e: {} }] }
";
        assert_eq!(CoShaMo::from_yaml(source).unwrap().to_yaml(), source);
    }

    #[test]
    fn writes_facets() {
        let source = r#"prefixes:
  ex: http://example.org/
shapes:
  ex:S:
    length: 5
    pattern: ['^a#: ''b''$', { regex: '\d', flags: i }, "a\nb"]
    properties:
      ex:p: { minLength: 1, maxLength: 5, totalDigits: 4, fractionDigits: 2 }
      ex:q: { minInclusive: 1, minExclusive: 0.5, maxInclusive: 7, maxExclusive: '"2020"^^ex:year', card: 0..1 }
"#;
        // The order of the patterns is not kept
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        let yaml = coshamo.to_yaml();
        assert_eq!(CoShaMo::from_yaml(&yaml).unwrap().shapes(), coshamo.shapes(), "{yaml}");
        for line in source.lines().filter(|line| !line.contains("pattern")) {
            assert!(yaml.contains(line), "{line}: {yaml}");
        }
        for pattern in ["'^a#: ''b''$'", "{ regex: '\\d', flags: i }", r#""a\nb""#] {
            assert!(yaml.contains(pattern), "{pattern}: {yaml}");
        }
    }

    #[test]
    fn writes_logical_operators() {
        let source = r#"prefixes:
  ex: http://example.org/
shapes:
  ex:S:
    targetClass: ex:C
    closed: true
    nodeKind: IRI
    shape: [ex:T, { properties: { ex:q: {} } }]
    not: [{ class: ex:C }, { nodeKind: IRI, or: [{ class: ex:C }, { shape: ex:T }] }]
    or: [{ values: [ex:a] }, { nodeKind: BNode, class: ex:D }]
    properties:
      ex:p: { and: [{ or: [{ nodeKind: IRI }, { shape: ex:T }] }, { or: [{ nodeKind: BNode }, { shape: ex:T }] }], card: 0..* }
      ex:q: { shape: { closed: true, nodeKind: IRI, properties: { ex:p: { card: 2 } } } }
  ex:T:
    values: []
"#;
        // The simplest form does not nest the node kind in the shape
        let simplest = source.replace(
            "{ shape: { closed: true, nodeKind: IRI, properties: { ex:p: { card: 2 } } } }",
            "{ nodeKind: IRI, shape: { closed: true, properties: { ex:p: { card: 2 } } } }",
        );
        assert_eq!(CoShaMo::from_yaml(source).unwrap().to_yaml(), simplest);
        let s = "shapes: { _:s: { or: [{ nodeKind: IRI }, ] } }";
        assert!(CoShaMo::from_yaml(s).unwrap().to_yaml().contains("nodeKind: IRI"));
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
        assert!(error(&property("ex:p: { values: [a] }")).contains("expected prefix:local"));
        assert!(error(&property("ex:p: { values: ['\"a'] }")).contains("invalid literal"));
        assert!(error(&property("ex:p: { values: [.inf] }")).contains("not a number of Turtle"));
        assert!(error(&property("ex:p: { values: [~] }")).contains("a value is not a string"));
        assert!(error("shapes: { _:s: { closed: maybe } }").contains("closed is not a boolean"));
        let expression = |e: &str| {
            error(&format!(
                "prefixes: {{ ex: http://e.org/ }}\nshapes: {{ ex:S: {{ expressions: {e} }} }}"
            ))
        };
        assert!(expression("{ ex:p: {} }").contains("expressions is not a list in ex:S"));
        assert!(expression("[{ card: 2 }]").contains("a triple expression of ex:S is empty"));
        assert!(expression("[{ anyOf: [] }]").contains("unknown key anyOf"));
        assert!(expression("[{ eachOf: { ex:p: {} } }]").contains("eachOf is not a list"));
        assert!(error(&property("ex:p: { minLength: -1 }")).contains("minLength is not a length in ex:p"));
        assert!(error(&property("ex:p: { minInclusive: ex:a }")).contains("minInclusive is not a literal in ex:p"));
        assert!(error(&property("ex:p: { pattern: { flags: i } }")).contains("no regex"));
        assert!(error(&property("ex:p: { pattern: { regex: a, flag: i } }")).contains("unknown key flag"));
        assert!(error(&property("ex:p: { pattern: '(' }")).contains("Not a valid pattern"));
        assert!(error(&property("ex:p: { or: { nodeKind: IRI } }")).contains("or is not a list in ex:p"));
        assert!(error(&property("ex:p: { or: [ex:S] }")).contains("an item of or in ex:p is not a mapping"));
        assert!(error(&property("ex:p: { not: { card: 1 } }")).contains("unknown key card"));
        assert!(error(&property("ex:p: { shape: { targetClass: ex:C } }")).contains("unknown key targetClass"));
        assert!(error(&property("ex:p: {}\n      <http://e.org/p>: {}")).contains("appears twice"));
        assert!(error(&property("ex:p: {}\n      ex:p: {}")).contains("duplicated key"));
    }
}

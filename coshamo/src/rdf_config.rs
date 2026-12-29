//! Conversions between CoShaMo and rdf-config.

use crate::dctap::show_path_kind;
use crate::{
    Annotations, Cardinality, CoShaMo, CoShaMoError, ConversionOptions, Literal, NodeKind, Obstacle, OrderedSet, Path,
    Property, Shape, ShapeLabel, TripleExpr, Value, ValueConstraint,
};
use prefixmap::PrefixMap;
use rdf_config::{Model, Object, ObjectValue, Predicate, RdfConfigModel, Scalar, Subject};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::Lang;
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfVocabulary, RdfsVocab, XsdVocab};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use tracing::debug;

type Result<T> = std::result::Result<T, CoShaMoError>;

/// The example values of a shape or a property are annotations with this predicate.
const SKOS_EXAMPLE: &str = "http://www.w3.org/2004/02/skos/core#example";

impl From<rdf_config::RdfConfigError> for CoShaMoError {
    fn from(error: rdf_config::RdfConfigError) -> Self {
        CoShaMoError::RdfConfigError {
            error: error.to_string(),
        }
    }
}

/// Converts rdf-config models to CoShaMo.
///
/// An example value gives the datatype or the node kind of the values. The examples and the names
/// of the variables are annotations of the result.
#[derive(Clone, Debug, Default)]
pub struct RdfConfig2CoShaMo {
    options: ConversionOptions,
    base: Option<IriS>,
}

impl RdfConfig2CoShaMo {
    pub fn new(options: ConversionOptions) -> Self {
        RdfConfig2CoShaMo { options, base: None }
    }

    /// The start of the labels of the shapes. A subject has a name, but not an IRI.
    #[must_use]
    pub fn with_base(mut self, base: Option<IriS>) -> Self {
        self.base = base;
        self
    }

    pub fn convert(&self, config: &RdfConfigModel) -> Result<CoShaMo> {
        let model = config.model()?;
        let mut prefixmap = PrefixMap::new();
        for (prefix, iri) in config.prefixes() {
            let iri: IriS = iri
                .parse()
                .map_err(|e: rudof_iri::error::IriSError| CoShaMoError::UnresolvedName {
                    name: format!("the prefix {prefix}"),
                    error: e.to_string(),
                })?;
            prefixmap.add_prefix(prefix, iri);
        }
        let mut reader = Reader {
            options: self.options,
            well_known: PrefixMap::basic(),
            prefixmap: &prefixmap,
            labels: BTreeMap::new(),
            subject: String::new(),
        };
        let mut labels = Vec::new();
        for (i, subject) in model.subjects.iter().enumerate() {
            let label = match &subject.name {
                Some(name) => {
                    let label = ShapeLabel::Iri(self.resolve_subject(name)?);
                    reader.labels.insert(name.clone(), label.clone());
                    label
                },
                None => ShapeLabel::BNode(format!("subject{}", i + 1)),
            };
            labels.push(label);
        }

        let mut shapes = Vec::new();
        for (label, subject) in labels.into_iter().zip(&model.subjects) {
            reader.subject = subject.name.clone().unwrap_or_else(|| "[]".to_owned());
            shapes.push((label, reader.convert_subject(subject)?));
        }
        // A class of several subjects does not tell which shape its instances have
        let mut uses: BTreeMap<IriS, usize> = BTreeMap::new();
        for (_, (_, classes)) in &shapes {
            classes
                .iter()
                .for_each(|class| *uses.entry(class.clone()).or_default() += 1);
        }
        let mut declared = prefixmap.clone();
        if declared.find("xsd").is_none() {
            // The converters of rdf-config also add it
            declared.add_prefix("xsd", IriS::new_unchecked(XsdVocab::BASE));
        }
        let mut coshamo = CoShaMo::new().with_prefixmap(declared);
        for (label, (shape, classes)) in shapes {
            let targets = classes.into_iter().filter(|class| uses[class] == 1);
            coshamo.add_shape(label, shape.with_target_classes(targets))?;
        }
        Ok(coshamo)
    }

    fn resolve_subject(&self, name: &str) -> Result<IriS> {
        let unresolved = |error: String| CoShaMoError::UnresolvedName {
            name: format!("the subject {name}"),
            error,
        };
        match &self.base {
            Some(base) => base.extend(name).map_err(|e| unresolved(e.to_string())),
            None => Err(unresolved("there is no base IRI".to_owned())),
        }
    }
}

struct Reader<'a> {
    options: ConversionOptions,
    prefixmap: &'a PrefixMap,
    /// For names such as `xsd:date`, which rdf-config accepts without a declaration.
    well_known: PrefixMap,
    labels: BTreeMap<String, ShapeLabel>,
    /// The subject of the errors.
    subject: String,
}

impl Reader<'_> {
    /// The shape of a subject, and the classes of its `rdf:type`.
    fn convert_subject(&self, subject: &Subject) -> Result<(Shape, OrderedSet<IriS>)> {
        let mut annotations = Annotations::default();
        let mut shape = Shape::new();
        for example in &subject.examples {
            if example == "[]" {
                shape = shape.with_constraint(ValueConstraint::NodeKind(NodeKind::BNode));
            } else if let Some(iri) = self.example_iri(example) {
                annotations.add(IriS::new_unchecked(SKOS_EXAMPLE), Value::Iri(iri));
            }
        }
        let classes = self.add_predicates(&mut shape, &subject.predicates)?;
        Ok((shape.with_annotations(annotations), classes))
    }

    fn add_predicates(&self, shape: &mut Shape, predicates: &[Predicate]) -> Result<OrderedSet<IriS>> {
        let mut members = Vec::new();
        let mut paths = Vec::new();
        let is_type = |predicate: &&Predicate| {
            matches!(predicate.name.as_str(), "a" | "rdf:type")
                || in_brackets(&predicate.name) == Some(RdfVocab::RDF_TYPE)
        };
        let types: Vec<_> = predicates.iter().filter(is_type).collect();
        let type_property = self.convert_types(&types)?;
        let mut classes = OrderedSet::new();
        for predicate in predicates {
            let (path, property) = if is_type(&predicate) {
                let path = Path::from(IriS::new_unchecked(RdfVocab::RDF_TYPE));
                match &type_property {
                    // All the types are in one property
                    Some(_) if paths.contains(&path) => continue,
                    Some((property, found)) => {
                        classes.clone_from(found);
                        (path, property.clone())
                    },
                    None => (path, self.convert_predicate(predicate)?),
                }
            } else {
                let path = Path::from(self.resolve(&predicate.name)?);
                let property = self.convert_predicate(predicate)?;
                // `p A* ; p B*` is the same as `p (A OR B)*`, and SHACL has only the second one
                let unlimited = Cardinality::new(0, None);
                let previous = members.iter_mut().find_map(|member| match member {
                    TripleExpr::Property(p, previous) if *p == path && previous.cardinality() == unlimited => {
                        Some(previous)
                    },
                    _ => None,
                });
                if let Some(previous) = previous.filter(|_| property.cardinality() == unlimited) {
                    let mut annotations = previous.annotations().clone();
                    annotations.extend(property.annotations().clone());
                    let value = ValueConstraint::or([previous.value().clone(), property.value().clone()]);
                    *previous = Property::new(value, unlimited).with_annotations(annotations);
                    continue;
                }
                (path, property)
            };
            paths.push(path.clone());
            members.push(TripleExpr::Property(path, property));
        }
        shape.add_triple_expr(TripleExpr::each_of(members, Cardinality::ONE));
        shape.sort_properties(&paths);
        Ok(classes)
    }

    /// The classes of a subject, which can be in several `a` predicates. It is `None` if there is
    /// something without a class.
    fn convert_types(&self, predicates: &[&Predicate]) -> Result<Option<(Property, OrderedSet<IriS>)>> {
        let mut classes = OrderedSet::new();
        let mut annotations = Annotations::default();
        for object in predicates.iter().flat_map(|predicate| &predicate.objects) {
            let ObjectValue::Examples(examples) = &object.value else {
                return Ok(None);
            };
            if examples.is_empty() {
                return Ok(None);
            }
            if let Some(name) = &object.name {
                annotations = annotations.with_label(name);
            }
            for example in examples {
                let Scalar::String(class) = example else {
                    return Ok(None);
                };
                classes.insert(self.resolve(class)?);
            }
        }
        if classes.is_empty() {
            return Ok(None);
        }
        let cardinality = match predicates {
            [predicate] => convert_cardinality(predicate, classes.len()),
            // The number of values is the one of all the predicates
            predicates => {
                let cardinalities = predicates.iter().map(|predicate| predicate.cardinality);
                let min = cardinalities.clone().any(|c| c.is_none_or(|c| c.min > 0));
                let max = cardinalities.map(|c| c.map_or(Some(1), |c| c.max)).sum::<Option<u32>>();
                let max = max.map(|max| max.max(count(classes.len())));
                Cardinality::new(min.into(), max)
            },
        };
        let value = if self.options.ignore_value_constraints() {
            ValueConstraint::Any
        } else {
            ValueConstraint::Values(classes.iter().cloned().map(Value::Iri).collect())
        };
        Ok(Some((
            Property::new(value, cardinality).with_annotations(annotations),
            classes,
        )))
    }

    fn convert_predicate(&self, predicate: &Predicate) -> Result<Property> {
        let mut annotations = Annotations::default();
        let mut alternatives = Vec::new();
        for object in &predicate.objects {
            if let Some(name) = &object.name {
                annotations = annotations.with_label(name);
            }
            alternatives.push(self.convert_object(&object.value, &mut annotations)?);
        }
        let cardinality = convert_cardinality(predicate, predicate.objects.len());
        let value = if self.options.ignore_value_constraints() || alternatives.is_empty() {
            ValueConstraint::Any
        } else {
            ValueConstraint::or(alternatives)
        };
        Ok(Property::new(value, cardinality).with_annotations(annotations))
    }

    fn convert_object(&self, value: &ObjectValue, annotations: &mut Annotations) -> Result<ValueConstraint> {
        let examples = match value {
            ObjectValue::BlankNode(predicates) => {
                let mut shape = Shape::new();
                self.add_predicates(&mut shape, predicates)?;
                let node_kind = ValueConstraint::NodeKind(NodeKind::BNode);
                return Ok(if predicates.is_empty() {
                    node_kind
                } else {
                    ValueConstraint::and([node_kind, shape.into()])
                });
            },
            ObjectValue::Examples(examples) => examples,
        };
        if examples.is_empty() {
            return Ok(ValueConstraint::Any);
        }
        let mut alternatives = Vec::new();
        for example in examples {
            let literal = match example {
                Scalar::String(text) => {
                    let text = text.trim();
                    if let Some(label) = self.labels.get(text) {
                        alternatives.push(ValueConstraint::Ref(label.clone()));
                        continue;
                    }
                    if self.is_iri(text) {
                        alternatives.push(ValueConstraint::NodeKind(NodeKind::Iri));
                        if let Some(iri) = self.example_iri(text) {
                            annotations.add(IriS::new_unchecked(SKOS_EXAMPLE), Value::Iri(iri));
                        }
                        continue;
                    }
                    self.convert_string(text)?
                },
                Scalar::Integer(n) => literal(n.to_string(), XsdVocab::XSD_INTEGER),
                // The converter to ShEx of rdf-config also writes xsd:float
                Scalar::Real(text) => literal(text.clone(), XsdVocab::XSD_FLOAT),
                Scalar::Boolean(b) => literal(b.to_string(), XsdVocab::XSD_BOOLEAN),
                Scalar::Timestamp(text) if text.len() == 10 => literal(text.clone(), XsdVocab::XSD_DATE),
                Scalar::Timestamp(text) => {
                    // YAML accepts spaces here, but XML Schema does not
                    let time = text[11..].replace(' ', "");
                    literal(format!("{}T{time}", &text[..10]), XsdVocab::XSD_DATE_TIME)
                },
            };
            alternatives.push(ValueConstraint::Datatype(literal.datatype().clone()));
            annotations.add(IriS::new_unchecked(SKOS_EXAMPLE), Value::Literal(literal));
        }
        Ok(ValueConstraint::or(alternatives))
    }

    /// A text, or a literal such as `"hoge"@en` or `"123"^^xsd:decimal`.
    fn convert_string(&self, text: &str) -> Result<Literal> {
        if let Some(rest) = text.strip_prefix('"') {
            if let Some((text, datatype)) = rest.rsplit_once("\"^^") {
                return Ok(Literal::new(text, self.resolve(datatype)?));
            }
            if let Some((text, lang)) = rest.rsplit_once("\"@")
                && let Ok(lang) = Lang::new(lang)
            {
                return Ok(Literal::lang_string(text, lang));
            }
        }
        Ok(Literal::string(text))
    }

    /// Only `<...>` and the names with a prefix of the document are IRIs. The others are text.
    fn is_iri(&self, text: &str) -> bool {
        is_iri(text, self.prefixmap)
    }

    fn example_iri(&self, text: &str) -> Option<IriS> {
        self.resolve(text)
            .inspect_err(|error| debug!("Skipped the example of an IRI: {error}"))
            .ok()
    }

    fn resolve(&self, name: &str) -> Result<IriS> {
        let unresolved = |error: String| CoShaMoError::UnresolvedName {
            name: format!("{name}, in the subject {}", self.subject),
            error,
        };
        if let Some(iri) = in_brackets(name) {
            return iri
                .parse()
                .map_err(|e: rudof_iri::error::IriSError| unresolved(e.to_string()));
        }
        if let Some(iri) = self.prefixmap.find(name) {
            return Ok(iri.clone());
        }
        let Some((prefix, local_name)) = name.split_once(':') else {
            return Err(unresolved("it is neither prefix:name nor <IRI>".to_owned()));
        };
        self.prefixmap
            .resolve_prefix_local(prefix, local_name)
            .or_else(|error| {
                self.well_known
                    .resolve_prefix_local(prefix, local_name)
                    .map_err(|_| error)
            })
            .map_err(|e| unresolved(e.to_string()))
    }
}

fn in_brackets(text: &str) -> Option<&str> {
    text.strip_prefix('<')?.strip_suffix('>')
}

fn is_iri(text: &str, prefixmap: &PrefixMap) -> bool {
    // rdf-config accepts a prefix without a colon
    let prefix = text.split_once(':').map_or(text, |(prefix, _)| prefix);
    in_brackets(text).is_some() || (!text.is_empty() && prefixmap.find(prefix).is_some())
}

fn literal(text: String, datatype: &str) -> Literal {
    Literal::new(text, IriS::new_unchecked(datatype))
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Without a suffix, each object of a predicate has at most one value.
fn convert_cardinality(predicate: &Predicate, objects: usize) -> Cardinality {
    match predicate.cardinality {
        Some(cardinality) => Cardinality::new(cardinality.min, cardinality.max),
        None => Cardinality::new(1, Some(count(objects.max(1)))),
    }
}

/// Converts a model to rdf-config. It fails if there is something in
/// [`CoShaMo::rdf_config_obstacles`].
///
/// rdf-config needs a name for each subject and each object, and an example for each kind of value.
/// They come from the annotations. If there are no annotations, the names come from the IRIs, and
/// the examples are standard values such as `text`.
pub fn coshamo2rdf_config(coshamo: &CoShaMo) -> Result<RdfConfigModel> {
    let mut writer = Writer::new(coshamo);
    let model = writer.convert(coshamo);
    if !writer.obstacles.is_empty() {
        return Err(CoShaMoError::NotInRdfConfig {
            obstacles: writer.obstacles,
        });
    }
    let prefixes = coshamo.prefixmap().iter();
    let prefixes = prefixes.map(|(prefix, iri)| (prefix.clone(), iri.to_string()));
    Ok(RdfConfigModel::from_model(&model, prefixes.collect())?)
}

impl CoShaMo {
    /// The parts of the model that rdf-config cannot represent. If the result is empty,
    /// [`coshamo2rdf_config`] can convert the model.
    pub fn rdf_config_obstacles(&self) -> Vec<Obstacle> {
        let mut writer = Writer::new(self);
        writer.convert(self);
        writer.obstacles
    }
}

/// Why a constraint is not in the document.
type Obstructed<T> = std::result::Result<T, String>;

struct Writer<'a> {
    prefixmap: &'a PrefixMap,
    /// The name of the subject of each shape.
    subjects: BTreeMap<&'a ShapeLabel, String>,
    /// The names of the objects, which are unique in the document.
    objects: HashSet<String>,
    /// The name of the subject that has the predicates.
    subject: String,
    obstacles: Vec<Obstacle>,
}

impl<'a> Writer<'a> {
    fn new(coshamo: &'a CoShaMo) -> Self {
        let mut subjects = BTreeMap::new();
        let mut used = HashSet::new();
        for label in coshamo.shapes().keys() {
            let name = match label {
                ShapeLabel::Iri(iri) => camel_case(local_name(iri)),
                ShapeLabel::BNode(id) => camel_case(id),
            };
            let numbered = (2..).map(|n| format!("{name}{n}"));
            let mut names = std::iter::once(name.clone()).chain(numbered);
            let name = names.find(|name| used.insert(name.clone())).unwrap_or(name);
            subjects.insert(label, name);
        }
        Writer {
            prefixmap: coshamo.prefixmap(),
            subjects,
            objects: HashSet::new(),
            subject: String::new(),
            obstacles: coshamo.start_obstacle().into_iter().collect(),
        }
    }

    fn convert(&mut self, coshamo: &CoShaMo) -> Model {
        let mut model = Model::default();
        for (label, shape) in coshamo.shapes() {
            self.subject = self.subjects[label].clone();
            let mut reasons = BTreeSet::new();
            let mut examples = Vec::new();
            for constraint in shape.constraint().conjuncts() {
                if *constraint == ValueConstraint::NodeKind(NodeKind::BNode) {
                    examples.push("[]".to_owned());
                } else {
                    reasons.insert(format!("a constraint on the focus node: {constraint}"));
                }
            }
            for value in shape.annotations().values(&IriS::new_unchecked(SKOS_EXAMPLE)) {
                if let Value::Iri(iri) = value {
                    examples.push(self.show(iri));
                }
            }
            let predicates = self.convert_shape(shape, &mut reasons);
            self.obstacles.extend(reasons.into_iter().map(|reason| Obstacle {
                shape: label.clone(),
                reason,
            }));
            model.subjects.push(Subject {
                name: Some(self.subject.clone()),
                examples,
                predicates,
            });
        }
        model
    }

    fn convert_shape(&mut self, shape: &Shape, reasons: &mut BTreeSet<String>) -> Vec<Predicate> {
        if shape.closed() {
            reasons.insert("CLOSED".to_owned());
        }
        if shape.closed_non_asserted() {
            reasons.insert("CLOSED for the non-asserted triples".to_owned());
        }
        if !shape.extends().is_empty() {
            reasons.insert("EXTENDS".to_owned());
        }
        let shape_members = shape.members();
        let mut properties = Vec::new();
        for member in &shape_members {
            let members = match member {
                TripleExpr::Property(path, property) => {
                    properties.push((path, property));
                    continue;
                },
                TripleExpr::EachOf(members, Cardinality::ONE) => members,
                group => {
                    reasons.insert(format!("alternatives or a group with a cardinality: {group}"));
                    continue;
                },
            };
            for member in members {
                match member {
                    // The predicates of a document are additive, but the rest of the shape is not
                    TripleExpr::Property(path, _) if shape.properties().contains_key(path) => {
                        reasons.insert(format!("several constraints on the same triples of {path}"));
                    },
                    TripleExpr::Property(path, property) => properties.push((path, property)),
                    group => _ = reasons.insert(format!("alternatives or a group with a cardinality: {group}")),
                }
            }
        }
        let mut predicates = Vec::new();
        let is_type = |path: &Path| path.predicate().is_some_and(|p| p.as_str() == RdfVocab::RDF_TYPE);
        let targets = shape.target_classes();
        if !targets.is_empty() && !properties.iter().any(|(path, _)| is_type(path)) {
            predicates.push(self.type_predicate(targets.iter(), None));
        }
        for (path, property) in properties {
            let converted = if is_type(path) {
                self.convert_types(property, targets)
            } else {
                self.convert_property(path, property)
                    .map_err(|reason| match reason.split_once(". ") {
                        Some((reason, explanation)) => format!("{reason}, in {path}. {explanation}"),
                        None => format!("{reason}, in {path}"),
                    })
            };
            match converted {
                Ok(predicate) => predicates.push(predicate),
                Err(reason) => _ = reasons.insert(reason),
            }
        }
        predicates
    }

    fn type_predicate<'b>(
        &self,
        classes: impl Iterator<Item = &'b IriS>,
        cardinality: Option<rdf_config::Cardinality>,
    ) -> Predicate {
        let objects = classes.map(|class| Object {
            name: None,
            value: ObjectValue::Examples(vec![Scalar::String(self.show(class))]),
        });
        Predicate {
            name: "a".to_owned(),
            cardinality,
            objects: objects.collect(),
        }
    }

    fn convert_types(&self, property: &Property, targets: &OrderedSet<IriS>) -> Obstructed<Predicate> {
        let other = || {
            format!(
                "a constraint on rdf:type that is not a list of classes: {}",
                property.value()
            )
        };
        if let Some(constraint) = property.set_constraints().first() {
            return Err(format!("the constraint {constraint}, in rdf:type"));
        }
        if !property.triple().is_any() {
            return Err("a constraint on the reifiers of the triples, in rdf:type".to_owned());
        }
        let ValueConstraint::Values(values) = property.value() else {
            return Err(other());
        };
        let classes = values.iter().map(|value| match value {
            Value::Iri(iri) => Some(iri),
            Value::Literal(_) | Value::TripleTerm(_) => None,
        });
        let classes: Vec<_> = classes.collect::<Option<_>>().ok_or_else(other)?;
        if classes.is_empty() {
            return Err(other());
        }
        if let Some(target) = targets.iter().find(|target| !classes.contains(target)) {
            return Err(format!(
                "the target class {target}, which is not in the values of rdf:type"
            ));
        }
        let cardinality = property.cardinality();
        let is_default = cardinality == Cardinality::new(1, Some(count(classes.len())));
        let cardinality = (!is_default).then(|| show_cardinality(cardinality));
        Ok(self.type_predicate(classes.into_iter(), cardinality))
    }

    fn convert_property(&mut self, path: &Path, property: &Property) -> Obstructed<Predicate> {
        let Path::Predicate(predicate) = path else {
            return Err(show_path_kind(path).to_owned());
        };
        if !property.triple().is_any() {
            return Err("a constraint on the reifiers of the triples".to_owned());
        }
        if let Some(constraint) = property.set_constraints().first() {
            return Err(format!("the constraint {constraint}"));
        }
        let annotations = property.annotations();
        let default_name = snake_case(local_name(predicate));
        let alternatives: Vec<_> = match property.value() {
            ValueConstraint::Or(constraints) => constraints.iter().collect(),
            constraint => vec![constraint],
        };
        let mut objects = Vec::new();
        for alternative in &alternatives {
            let value = self.convert_value(alternative, annotations)?;
            let labels: Vec<_> = annotations
                .values(&RdfsVocab::rdfs_label())
                .filter_map(|label| match label {
                    Value::Literal(label) => Some(snake_case(label.lexical_form())),
                    Value::Iri(_) | Value::TripleTerm(_) => None,
                })
                .collect();
            // Objects with the same constraint have one name for each example
            if let ObjectValue::Examples(examples) = &value
                && alternatives.len() == 1
                && labels.len() > 1
                && labels.len() == examples.len()
            {
                for (label, example) in labels.into_iter().zip(examples) {
                    objects.push(Object {
                        name: Some(self.unique_name(label)),
                        value: ObjectValue::Examples(vec![example.clone()]),
                    });
                }
                continue;
            }
            let name = match (alternative, annotations.label()) {
                // A blank node has no name if it has predicates
                _ if matches!(value, ObjectValue::BlankNode(_)) => None,
                // The labels do not tell which alternative they are about
                (_, Some(label)) if alternatives.len() == 1 => Some(snake_case(label)),
                (ValueConstraint::Ref(label), _) if alternatives.len() > 1 => {
                    self.subjects.get(label).map(|name| snake_case(name))
                },
                _ => Some(default_name.clone()),
            };
            objects.push(Object {
                name: name.map(|name| self.unique_name(name)),
                value,
            });
        }
        let cardinality = property.cardinality();
        // Several objects without a suffix can have several values
        let needs_suffix = cardinality != Cardinality::ONE || objects.len() > 1;
        Ok(Predicate {
            name: self.show(predicate),
            cardinality: needs_suffix.then(|| show_cardinality(cardinality)),
            objects,
        })
    }

    fn unique_name(&mut self, name: String) -> String {
        let long_name = format!("{}_{name}", snake_case(&self.subject));
        let numbered = (2..).map(|n| format!("{long_name}_{n}"));
        let mut names = [name.clone(), long_name.clone()].into_iter().chain(numbered);
        names.find(|name| self.objects.insert(name.clone())).unwrap_or(name)
    }

    fn convert_value(&mut self, constraint: &ValueConstraint, annotations: &Annotations) -> Obstructed<ObjectValue> {
        let unsupported = || format!("the constraint {constraint}. An example value is not a constraint");
        let examples = IriS::new_unchecked(SKOS_EXAMPLE);
        let examples = annotations.values(&examples);
        let scalars: Vec<_> = match constraint {
            ValueConstraint::Any => Vec::new(),
            ValueConstraint::Ref(label) => {
                let name = self.subjects.get(label);
                let name = name.ok_or_else(|| format!("a reference to {label}, which is not in the model"))?;
                vec![Scalar::String(name.clone())]
            },
            ValueConstraint::NodeKind(NodeKind::BNode) => return Ok(ObjectValue::BlankNode(Vec::new())),
            ValueConstraint::NodeKind(NodeKind::Iri) => {
                let iris = examples.filter_map(|value| match value {
                    Value::Iri(iri) => Some(Scalar::String(self.show(iri))),
                    Value::Literal(_) | Value::TripleTerm(_) => None,
                });
                or_default(iris, || Scalar::String("<http://example.org/example>".to_owned()))
            },
            ValueConstraint::Datatype(datatype) => {
                let literals = examples.filter_map(|value| match value {
                    Value::Literal(literal) if literal.datatype() == datatype => Some(self.convert_literal(literal)),
                    _ => None,
                });
                or_default(literals, || self.convert_literal(&standard_example(datatype)))
            },
            ValueConstraint::And(constraints) => {
                let mut constraints = constraints.iter();
                let (Some(ValueConstraint::NodeKind(NodeKind::BNode)), Some(ValueConstraint::Shape(shape)), None) =
                    (constraints.next(), constraints.next(), constraints.next())
                else {
                    return Err(unsupported());
                };
                let mut reasons = BTreeSet::new();
                let predicates = self.convert_shape(shape, &mut reasons);
                return match reasons.pop_first() {
                    Some(reason) => Err(format!("a blank node with {reason}")),
                    None => Ok(ObjectValue::BlankNode(predicates)),
                };
            },
            _ => return Err(unsupported()),
        };
        Ok(ObjectValue::Examples(scalars))
    }

    /// The shortest form that rdf-config reads as the same literal.
    fn convert_literal(&self, literal: &Literal) -> Scalar {
        let text = literal.lexical_form();
        let scalar = match literal.datatype().as_str() {
            _ if literal.lang().is_some() => None,
            XsdVocab::XSD_STRING => {
                let is_text = !is_iri(text, self.prefixmap)
                    && !text.starts_with('"')
                    && text.trim() == text
                    && !text.is_empty()
                    && !self.subjects.values().any(|name| name == text);
                is_text.then(|| Scalar::String(text.to_owned()))
            },
            datatype => Scalar::from_plain_text(text).filter(|scalar| match scalar {
                // The number can have another text, for example `007`
                Scalar::Integer(n) => datatype == XsdVocab::XSD_INTEGER && n.to_string() == text,
                Scalar::Real(_) => datatype == XsdVocab::XSD_FLOAT,
                Scalar::Boolean(_) => datatype == XsdVocab::XSD_BOOLEAN,
                Scalar::Timestamp(_) if text.len() == 10 => datatype == XsdVocab::XSD_DATE,
                Scalar::Timestamp(_) => datatype == XsdVocab::XSD_DATE_TIME && !text.contains(' '),
                Scalar::String(_) => false,
            }),
        };
        scalar.unwrap_or_else(|| {
            Scalar::String(match literal.lang() {
                Some(lang) => {
                    let direction = literal.direction().map(|d| format!("--{d}")).unwrap_or_default();
                    format!("\"{text}\"@{}{direction}", lang.as_str())
                },
                None => format!("\"{text}\"^^{}", self.show(literal.datatype())),
            })
        })
    }

    fn show(&self, iri: &IriS) -> String {
        let is_simple = |name: &String| {
            let resolved = name
                .split_once(':')
                .map(|(prefix, name)| self.prefixmap.resolve_prefix_local(prefix, name));
            !name.contains(char::is_whitespace) && matches!(resolved, Some(Ok(resolved)) if resolved == *iri)
        };
        if let Some(name) = self.prefixmap.qualify_optional(iri).filter(is_simple) {
            return name;
        }
        // rdf-config knows this prefix without a declaration
        match iri.as_str().strip_prefix(XsdVocab::BASE) {
            Some(name) if self.prefixmap.find("xsd").is_none() => format!("xsd:{name}"),
            _ => format!("<{iri}>"),
        }
    }
}

fn or_default(scalars: impl Iterator<Item = Scalar>, default: impl Fn() -> Scalar) -> Vec<Scalar> {
    let mut scalars: Vec<_> = scalars.collect();
    if scalars.is_empty() {
        scalars.push(default());
    }
    scalars
}

fn show_cardinality(cardinality: Cardinality) -> rdf_config::Cardinality {
    rdf_config::Cardinality {
        min: cardinality.min(),
        max: cardinality.max(),
    }
}

/// An example of a datatype, for a model without examples.
fn standard_example(datatype: &IriS) -> Literal {
    let text = match datatype.as_str() {
        RdfVocab::RDF_LANG_STRING => {
            return Lang::new("en").map_or_else(|_| Literal::string("text"), |lang| Literal::lang_string("text", lang));
        },
        XsdVocab::XSD_BOOLEAN => "true",
        XsdVocab::XSD_FLOAT | XsdVocab::XSD_DOUBLE | XsdVocab::XSD_DECIMAL => "1.5",
        XsdVocab::XSD_DATE => "2020-01-01",
        XsdVocab::XSD_DATE_TIME => "2020-01-01T00:00:00Z",
        XsdVocab::XSD_TIME => "00:00:00",
        XsdVocab::XSD_G_YEAR => "2020",
        XsdVocab::XSD_NEGATIVE_INTEGER | XsdVocab::XSD_NON_POSITIVE_INTEGER => "-1",
        XsdVocab::XSD_INTEGER
        | XsdVocab::XSD_POSITIVE_INTEGER
        | XsdVocab::XSD_NON_NEGATIVE_INTEGER
        | XsdVocab::XSD_LONG
        | XsdVocab::XSD_INT
        | XsdVocab::XSD_SHORT
        | XsdVocab::XSD_BYTE
        | XsdVocab::XSD_UNSIGNED_LONG
        | XsdVocab::XSD_UNSIGNED_INT
        | XsdVocab::XSD_UNSIGNED_SHORT
        | XsdVocab::XSD_UNSIGNED_BYTE => "1",
        _ => "text",
    };
    Literal::new(text, datatype.clone())
}

fn local_name(iri: &IriS) -> &str {
    let iri = iri.as_str().trim_end_matches(['/', '#']);
    iri.rsplit(['/', '#', ':']).next().unwrap_or(iri)
}

/// The words of a name such as `birthDate`, `birth-date` or `Birth date`.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut previous = ' ';
    for c in name.chars() {
        let starts_word = c.is_ascii_uppercase() && (previous.is_ascii_lowercase() || previous.is_ascii_digit());
        if starts_word || !c.is_ascii_alphanumeric() {
            words.push(String::new());
        }
        if c.is_ascii_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.push(c);
        }
        previous = c;
    }
    words.retain(|word| !word.is_empty());
    words
}

fn camel_case(name: &str) -> String {
    let words = words(name).into_iter().map(|word| {
        let (first, rest) = word.split_at(1);
        first.to_ascii_uppercase() + rest
    });
    let name: String = words.collect();
    if name.starts_with(|c: char| c.is_ascii_uppercase()) {
        name
    } else {
        // The name must start with a letter
        format!("Shape{name}")
    }
}

fn snake_case(name: &str) -> String {
    let name = words(name).join("_").to_ascii_lowercase();
    if name.is_empty() { "value".to_owned() } else { name }
}

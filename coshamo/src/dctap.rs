//! Conversions between CoShaMo and DCTAP.

use crate::{
    Annotations, Bound, Cardinality, CoShaMo, CoShaMoError, ConversionOptions, Facet, Literal, NodeKind, Obstacle,
    OrderedSet, Path, Pattern, Property, Shape, ShapeLabel, Stem, TripleExpr, Value, ValueConstraint,
};
use dctap::{BasicNodeType, DCTap, DatatypeId, NodeType, Number, PropertyId, ShapeId, TapShape, TapStatement};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::Lang;
use rudof_rdf::rdf_core::vocabs::{RdfVocab, XsdVocab};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, CoShaMoError>;

/// Converts DCTAP profiles to CoShaMo.
///
/// The names of a profile have no declarations, so the prefixes and the base are here. A name can
/// also be a full IRI, such as `<http://example.org/name>`.
#[derive(Clone, Debug)]
pub struct Dctap2CoShaMo {
    options: ConversionOptions,
    base: Option<IriS>,
    prefixmap: PrefixMap,
    value_shape_delimiter: char,
}

impl Default for Dctap2CoShaMo {
    fn default() -> Self {
        Self::new(ConversionOptions::default())
    }
}

impl Dctap2CoShaMo {
    pub fn new(options: ConversionOptions) -> Self {
        Dctap2CoShaMo {
            options,
            base: None,
            prefixmap: PrefixMap::basic(),
            value_shape_delimiter: ' ',
        }
    }

    /// The start of the names without a prefix.
    #[must_use]
    pub fn with_base(mut self, base: Option<IriS>) -> Self {
        self.base = base;
        self
    }

    #[must_use]
    pub fn with_prefixmap(mut self, prefixmap: PrefixMap) -> Self {
        self.prefixmap = prefixmap;
        self
    }

    /// The character between the shapes of a `valueShape` cell. White space always separates them.
    #[must_use]
    pub fn with_value_shape_delimiter(mut self, delimiter: char) -> Self {
        self.value_shape_delimiter = delimiter;
        self
    }

    pub fn convert(&self, tap: &DCTap) -> Result<CoShaMo> {
        // The rows of a shape can be in several places
        let mut shapes: Vec<(ShapeLabel, Vec<&TapShape>)> = Vec::new();
        for tap_shape in tap.shapes() {
            let id = tap_shape.shape_id().unwrap_or_default();
            let label = ShapeLabel::Iri(self.resolve(id.str(), id.line())?);
            match shapes.iter_mut().find(|(l, _)| *l == label) {
                Some((_, parts)) => parts.push(tap_shape),
                None => shapes.push((label, vec![tap_shape])),
            }
        }
        let mut coshamo = CoShaMo::new().with_prefixmap(self.prefixmap.clone());
        for (label, parts) in shapes {
            coshamo.add_shape(label, self.convert_shape(&parts)?)?;
        }
        Ok(coshamo)
    }

    fn convert_shape(&self, parts: &[&TapShape]) -> Result<Shape> {
        let mut properties = Vec::new();
        let mut paths = Vec::new();
        let mut extends = Vec::new();
        let mut annotations = Annotations::default();
        for part in parts {
            for id in part.extends() {
                extends.push(ShapeLabel::Iri(self.resolve(id.str(), id.line())?));
            }
            if let Some(label) = part.shape_label().filter(|label| !label.is_empty()) {
                annotations = annotations.with_label(label);
            }
            for statement in part.statements() {
                let id = statement.property_id();
                let path = Path::from(self.resolve(id.str(), id.line())?);
                paths.push(path.clone());
                properties.push(TripleExpr::Property(path, self.convert_property(statement)?));
            }
        }
        let mut shape = Shape::new().with_extends(extends).with_annotations(annotations);
        shape.add_triple_expr(TripleExpr::each_of(properties, Cardinality::ONE));
        shape.sort_properties(&paths);
        Ok(shape)
    }

    fn convert_property(&self, statement: &TapStatement) -> Result<Property> {
        let min = u32::from(statement.mandatory().unwrap_or(true));
        let max = (statement.repeatable() != Some(true)).then_some(1);
        let value = if self.options.ignore_value_constraints() {
            ValueConstraint::Any
        } else {
            self.convert_value(statement)?
        };
        let mut annotations = Annotations::default();
        if let Some(label) = statement.property_label() {
            annotations = annotations.with_label(label);
        }
        if let Some(note) = statement.note() {
            annotations = annotations.with_comment(note);
        }
        Ok(Property::new(value, Cardinality::new(min, max)).with_annotations(annotations))
    }

    fn convert_value(&self, statement: &TapStatement) -> Result<ValueConstraint> {
        let line = statement.source_line_number();
        let node_types = node_types(statement);
        let mut datatypes = Vec::new();
        for id in statement.value_datatype() {
            datatypes.push(self.resolve(id.str(), id.line())?);
        }
        let base = self.convert_node_type(&node_types, &datatypes, line)?;
        let value = match statement.value_constraint() {
            None => base,
            Some(constraint) => self.convert_constraint(constraint, base, &node_types, &datatypes, line)?,
        };
        let mut references = Vec::new();
        if let Some(id) = statement.value_shape() {
            let is_delimiter = |c: char| c == self.value_shape_delimiter || c.is_whitespace();
            for name in id.str().split(is_delimiter).filter(|name| !name.is_empty()) {
                references.push(ValueConstraint::Ref(ShapeLabel::Iri(self.resolve(name, id.line())?)));
            }
        }
        if references.is_empty() {
            Ok(value)
        } else {
            Ok(ValueConstraint::and([value, ValueConstraint::or(references)]))
        }
    }

    /// The node types and the datatypes. A datatype is only about the literals.
    fn convert_node_type(
        &self,
        node_types: &BTreeSet<NodeKind>,
        datatypes: &[IriS],
        line: u64,
    ) -> Result<ValueConstraint> {
        if datatypes.is_empty() {
            return Ok(to_constraint(node_types));
        }
        if !node_types.is_empty() && !node_types.contains(&NodeKind::Literal) {
            self.options.unsupported(&format!(
                "a valueDataType if the valueNodeType is not literal, in line {line} of the DCTAP profile"
            ))?;
            return Ok(to_constraint(node_types));
        }
        let others: BTreeSet<_> = node_types
            .iter()
            .copied()
            .filter(|nk| *nk != NodeKind::Literal)
            .collect();
        let others = (!others.is_empty()).then(|| to_constraint(&others));
        let datatypes = datatypes.iter().cloned().map(ValueConstraint::Datatype);
        Ok(ValueConstraint::or(datatypes.chain(others)))
    }

    fn convert_constraint(
        &self,
        constraint: &dctap::ValueConstraint,
        base: ValueConstraint,
        node_types: &BTreeSet<NodeKind>,
        datatypes: &[IriS],
        line: u64,
    ) -> Result<ValueConstraint> {
        use dctap::ValueConstraint as Tap;
        let length = |n: &usize| {
            u32::try_from(*n).map_err(|_| CoShaMoError::not_implemented(format!("the length {n} in line {line}")))
        };
        let facet = match constraint {
            Tap::PickList(values) => {
                // The values have the node types and the datatypes of the statement
                return self.convert_picklist(values, node_types, datatypes, line);
            },
            Tap::IRIStem(stems) => {
                let mut iris = Vec::new();
                for stem in stems {
                    iris.push(Stem::Iri(self.resolve(stem, line)?).into());
                }
                let accepts_iris =
                    datatypes.is_empty() && (node_types.is_empty() || node_types.contains(&NodeKind::Iri));
                return self.restrict(ValueConstraint::or(iris), base, accepts_iris, line);
            },
            Tap::LanguageTag(tags) => {
                let mut languages = Vec::new();
                for tag in tags {
                    let lang = Lang::new(tag).map_err(|e| CoShaMoError::UnresolvedName {
                        name: format!("the language {tag} in line {line}"),
                        error: e.to_string(),
                    })?;
                    languages.push(Stem::Language(lang).into());
                }
                let accepts_strings = (datatypes.is_empty() && node_types.is_empty())
                    || (datatypes.is_empty() && node_types.contains(&NodeKind::Literal))
                    || datatypes.iter().any(|d| d.as_str() == RdfVocab::RDF_LANG_STRING);
                return self.restrict(ValueConstraint::or(languages), base, accepts_strings, line);
            },
            Tap::Pattern(regex) => Facet::Pattern(Pattern::new(regex, "")?),
            Tap::MinLength(n) => Facet::MinLength(length(n)?),
            Tap::MaxLength(n) => Facet::MaxLength(length(n)?),
            Tap::MinInclusive(n) => Facet::MinInclusive(convert_number(n)),
            Tap::MinExclusive(n) => Facet::MinExclusive(convert_number(n)),
            Tap::MaxInclusive(n) => Facet::MaxInclusive(convert_number(n)),
            Tap::MaxExclusive(n) => Facet::MaxExclusive(convert_number(n)),
        };
        Ok(ValueConstraint::and([base, facet.into()]))
    }

    /// A constraint that is stricter than the node types and the datatypes of its statement.
    fn restrict(
        &self,
        constraint: ValueConstraint,
        base: ValueConstraint,
        is_stricter: bool,
        line: u64,
    ) -> Result<ValueConstraint> {
        if is_stricter {
            return Ok(constraint);
        }
        self.options.unsupported(&format!(
            "a valueConstraint that no value with the valueNodeType and the valueDataType satisfies, in line {line} of the DCTAP profile"
        ))?;
        Ok(ValueConstraint::and([constraint, base]))
    }

    fn convert_picklist(
        &self,
        values: &[dctap::Value],
        node_types: &BTreeSet<NodeKind>,
        datatypes: &[IriS],
        line: u64,
    ) -> Result<ValueConstraint> {
        let only_literals = match node_types.contains(&NodeKind::Literal) {
            true => node_types.len() == 1,
            false => node_types.is_empty() && !datatypes.is_empty(),
        };
        let only_iris = !node_types.is_empty() && !node_types.contains(&NodeKind::Literal);
        let string = [IriS::new_unchecked(XsdVocab::XSD_STRING)];
        let datatypes = if datatypes.is_empty() { &string } else { datatypes };
        let mut converted = OrderedSet::new();
        for value in values {
            let text = match value {
                dctap::Value::Iri(iri) => {
                    converted.insert(Value::Iri(iri.clone()));
                    continue;
                },
                dctap::Value::Str(text) => text,
            };
            if only_iris || (!only_literals && looks_like_iri(text)) {
                converted.insert(Value::Iri(self.resolve(text, line)?));
                continue;
            }
            for datatype in datatypes {
                if datatype.as_str() == RdfVocab::RDF_LANG_STRING {
                    return Err(CoShaMoError::not_implemented(format!(
                        "a picklist of strings without their language, in line {line} of the DCTAP profile"
                    )));
                }
                converted.insert(Value::Literal(Literal::new(text, datatype.clone())));
            }
        }
        Ok(ValueConstraint::Values(converted))
    }

    fn resolve(&self, name: &str, line: u64) -> Result<IriS> {
        let unresolved = |error: String| CoShaMoError::UnresolvedName {
            name: format!("{name} in line {line} of the DCTAP profile"),
            error,
        };
        if let Some(iri) = name.strip_prefix('<').and_then(|name| name.strip_suffix('>')) {
            return iri
                .parse()
                .map_err(|e: rudof_iri::error::IriSError| unresolved(e.to_string()));
        }
        let extend_base = |name: &str| match &self.base {
            Some(base) => base.extend(name).map_err(|e| unresolved(e.to_string())),
            None => Err(unresolved("there is no base IRI".to_owned())),
        };
        let Some((prefix, local_name)) = name.split_once(':') else {
            return extend_base(name);
        };
        match self.prefixmap.resolve_prefix_local(prefix, local_name) {
            Ok(iri) => Ok(iri),
            Err(_) if prefix.is_empty() => extend_base(local_name),
            Err(_) if is_full_iri(name) => name
                .parse()
                .map_err(|e: rudof_iri::error::IriSError| unresolved(e.to_string())),
            Err(e) => Err(unresolved(e.to_string())),
        }
    }
}

fn is_full_iri(name: &str) -> bool {
    name.contains("://")
        || ["urn:", "mailto:", "tag:", "tel:"]
            .iter()
            .any(|scheme| name.starts_with(scheme))
}

/// If a value of a picklist without a node type is an IRI: `ex:a` and `<http://example.org/a>`, but
/// not `12:30`.
fn looks_like_iri(text: &str) -> bool {
    if text.starts_with('<') && text.ends_with('>') {
        return true;
    }
    let is_prefix = |prefix: &str| {
        !prefix.starts_with(|c: char| c.is_ascii_digit())
            && prefix
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
    };
    !text.contains(char::is_whitespace) && text.split_once(':').is_some_and(|(prefix, _)| is_prefix(prefix))
}

fn node_types(statement: &TapStatement) -> BTreeSet<NodeKind> {
    let node_types = match statement.value_nodetype() {
        None => &[],
        Some(NodeType::Basic(node_type)) => std::slice::from_ref(node_type),
        Some(NodeType::Or(node_types)) => &node_types[..],
    };
    let node_types = node_types.iter().map(|node_type| match node_type {
        BasicNodeType::Iri => NodeKind::Iri,
        BasicNodeType::BNode => NodeKind::BNode,
        BasicNodeType::Literal => NodeKind::Literal,
    });
    node_types.collect()
}

fn to_constraint(node_types: &BTreeSet<NodeKind>) -> ValueConstraint {
    let has = |node_kind| node_types.contains(&node_kind);
    ValueConstraint::NodeKind(
        match (has(NodeKind::Iri), has(NodeKind::BNode), has(NodeKind::Literal)) {
            (true, false, false) => NodeKind::Iri,
            (false, true, false) => NodeKind::BNode,
            (false, false, true) => NodeKind::Literal,
            (true, true, false) => NodeKind::NonLiteral,
            (false, true, true) => NodeKind::BNodeOrLiteral,
            (true, false, true) => NodeKind::IriOrLiteral,
            (true, true, true) | (false, false, false) => return ValueConstraint::Any,
        },
    )
}

fn convert_number(number: &Number) -> Bound {
    let text = number.to_string();
    let datatype = match number {
        Number::Int(_) => XsdVocab::XSD_INTEGER,
        // A number such as 2.0 has no decimals here
        Number::Double(_) if !text.contains('.') => XsdVocab::XSD_INTEGER,
        Number::Double(_) => XsdVocab::XSD_DECIMAL,
    };
    Bound::new(Literal::new(text, IriS::new_unchecked(datatype)))
}

/// Converts a model to a DCTAP profile. It fails if there is something in
/// [`CoShaMo::dctap_obstacles`].
///
/// DCTAP has no prefix declarations. The profile uses the prefixes of the model, and
/// [`Dctap2CoShaMo::with_prefixmap`] needs them to read it. A name without a prefix is a full IRI,
/// such as `<http://example.org/name>`.
pub fn coshamo2dctap(coshamo: &CoShaMo) -> Result<DCTap> {
    let mut writer = TapWriter::new(coshamo);
    let tap = writer.convert(coshamo);
    if writer.obstacles.is_empty() {
        Ok(tap)
    } else {
        Err(CoShaMoError::NotInDctap {
            obstacles: writer.obstacles,
        })
    }
}

impl CoShaMo {
    /// The parts of the model that DCTAP cannot represent. If the result is empty,
    /// [`coshamo2dctap`] can convert the model.
    pub fn dctap_obstacles(&self) -> Vec<Obstacle> {
        let mut writer = TapWriter::new(self);
        writer.convert(self);
        writer.obstacles
    }
}

/// Why a constraint is not in the profile.
type Obstructed<T> = std::result::Result<T, String>;

struct TapWriter<'a> {
    prefixmap: &'a PrefixMap,
    obstacles: Vec<Obstacle>,
}

impl<'a> TapWriter<'a> {
    fn new(coshamo: &'a CoShaMo) -> Self {
        TapWriter {
            prefixmap: coshamo.prefixmap(),
            obstacles: coshamo.start_obstacle().into_iter().collect(),
        }
    }

    fn convert(&mut self, coshamo: &CoShaMo) -> DCTap {
        let mut tap = DCTap::new();
        for (label, shape) in coshamo.shapes() {
            let (tap_shape, reasons) = self.convert_shape(label, shape);
            let reasons: BTreeSet<_> = reasons.into_iter().collect();
            self.obstacles.extend(reasons.into_iter().map(|reason| Obstacle {
                shape: label.clone(),
                reason,
            }));
            tap.add_shape(&tap_shape);
        }
        tap
    }

    fn convert_shape(&self, label: &ShapeLabel, shape: &Shape) -> (TapShape, Vec<String>) {
        let mut reasons = Vec::new();
        let mut tap_shape = TapShape::new(0);
        match self.show_label(label) {
            Ok(id) => tap_shape.set_shape_id(&ShapeId::new(&id, 0)),
            Err(reason) => reasons.push(reason),
        }
        if let Some(label) = shape.annotations().label() {
            tap_shape.set_shape_label(label);
        }
        for label in shape.extends() {
            match self.show_label(label) {
                Ok(id) => tap_shape.add_extends_id(&ShapeId::new(&id, 0), 0),
                Err(reason) => reasons.push(reason),
            }
        }
        if shape.closed() {
            reasons.push("CLOSED".to_owned());
        }
        if shape.closed_non_asserted() {
            reasons.push("CLOSED for the non-asserted triples".to_owned());
        }
        if !shape.constraint().is_any() {
            reasons.push(format!("a constraint on the focus node: {}", shape.constraint()));
        }

        let shape_members = shape.members();
        let mut rows = Vec::new();
        for member in &shape_members {
            let members = match member {
                TripleExpr::Property(path, property) => {
                    rows.push((path, property));
                    continue;
                },
                TripleExpr::EachOf(members, Cardinality::ONE) => members,
                group => {
                    reasons.push(format!("alternatives or a group with a cardinality: {group}"));
                    continue;
                },
            };
            for member in members {
                match member {
                    // The rows of a profile are additive, but the rest of the shape is not
                    TripleExpr::Property(path, _) if shape.properties().contains_key(path) => {
                        reasons.push(format!("several constraints on the same triples of {path}"));
                    },
                    TripleExpr::Property(path, property) => rows.push((path, property)),
                    group => reasons.push(format!("alternatives or a group with a cardinality: {group}")),
                }
            }
        }
        for (path, property) in rows {
            match self.convert_property(path, property) {
                Ok(statement) => tap_shape.add_statement(statement),
                Err(reason) => reasons.push(format!("{reason}, in {path}")),
            }
        }
        (tap_shape, reasons)
    }

    fn convert_property(&self, path: &Path, property: &Property) -> Obstructed<TapStatement> {
        let Path::Predicate(predicate) = path else {
            return Err(show_path_kind(path).to_owned());
        };
        if !property.triple().is_any() {
            return Err("a constraint on the reifiers of the triples".to_owned());
        }
        if let Some(constraint) = property.set_constraints().first() {
            return Err(format!("the constraint {constraint}"));
        }
        let mut statement = TapStatement::new(PropertyId::new(&self.show(predicate), 0));
        let cardinality = property.cardinality();
        let repeatable = match (cardinality.min(), cardinality.max()) {
            (0 | 1, Some(1)) => false,
            (0 | 1, None) => true,
            _ => return Err(format!("the cardinality {cardinality}")),
        };
        statement.set_mandatory(cardinality.min() == 1);
        statement.set_repeatable(repeatable);
        if let Some(label) = property.annotations().label() {
            statement.set_property_label(label);
        }
        if let Some(comment) = property.annotations().comment() {
            statement.set_note(comment);
        }
        self.convert_value(property.value(), &mut statement)?;
        Ok(statement)
    }

    fn convert_value(&self, value: &ValueConstraint, statement: &mut TapStatement) -> Obstructed<()> {
        let mut bases: Vec<Base> = Vec::new();
        let mut constraints = Vec::new();
        let mut references = None;
        for conjunct in value.conjuncts() {
            if let Some(base) = Base::new(conjunct) {
                bases.push(base);
            } else if let Some(labels) = to_references(conjunct) {
                let labels: Obstructed<Vec<_>> = labels.into_iter().map(|label| self.show_label(label)).collect();
                if references.replace(labels?.join(" ")).is_some() {
                    return Err("several conditions on the shape of the values".to_owned());
                }
            } else {
                constraints.push(conjunct);
            }
        }
        if let [ValueConstraint::Values(values)] = constraints[..] {
            // The node types and the datatypes come from the values
            if !bases.iter().all(|base| values.iter().all(|value| base.accepts(value))) {
                return Err("a value set with another constraint on the same values".to_owned());
            }
            self.convert_values(values, statement)?;
        } else {
            let base = match &bases[..] {
                [] => None,
                [base] => Some(base),
                _ => return Err("a datatype and a node kind".to_owned()),
            };
            if let Some(base) = base {
                base.write(self, statement);
            }
            match constraints[..] {
                [] => {},
                [constraint] => statement.set_value_constraint(&self.convert_constraint(constraint, base)?),
                _ => {
                    let constraints: Vec<_> = constraints.iter().map(ToString::to_string).collect();
                    return Err(format!(
                        "several constraints on the values: {}",
                        constraints.join(" AND ")
                    ));
                },
            }
        }
        if let Some(references) = references {
            statement.set_value_shape(&ShapeId::new(&references, 0));
        }
        Ok(())
    }

    fn convert_values(&self, values: &OrderedSet<Value>, statement: &mut TapStatement) -> Obstructed<()> {
        let mut texts = Vec::new();
        let mut datatypes = BTreeSet::new();
        for value in values {
            let text = match value {
                Value::Iri(iri) => self.show(iri),
                Value::Literal(literal) if literal.lang().is_some() => {
                    return Err(format!("a value with a language: {literal}"));
                },
                Value::Literal(literal) => literal.lexical_form().to_owned(),
                Value::TripleTerm(_) => return Err(format!("a triple term: {value}")),
            };
            if text.contains(['|', '\n', '\r']) || text.trim() != text || text.is_empty() {
                return Err(format!("a value that a picklist cannot have: {value}"));
            }
            texts.push(dctap::Value::new(&text));
            datatypes.insert(match value {
                Value::Iri(_) | Value::TripleTerm(_) => None,
                Value::Literal(literal) => Some(literal.datatype()),
            });
        }
        let datatype = match (datatypes.pop_first(), datatypes.is_empty()) {
            (Some(datatype), true) => datatype,
            (None, _) => return Err("a value set without values".to_owned()),
            (Some(_), false) => return Err("a value set with IRIs and literals, or with several datatypes".to_owned()),
        };
        if let Some(datatype) = datatype {
            statement.set_value_nodetype(&NodeType::Basic(BasicNodeType::Literal));
            statement.set_value_datatype(&[self.datatype_id(datatype)]);
        } else {
            statement.set_value_nodetype(&NodeType::Basic(BasicNodeType::Iri));
        }
        statement.set_value_constraint(&dctap::ValueConstraint::picklist(texts));
        Ok(())
    }

    fn convert_constraint(
        &self,
        constraint: &ValueConstraint,
        base: Option<&Base>,
    ) -> Obstructed<dctap::ValueConstraint> {
        use dctap::ValueConstraint as Tap;
        let facet = match constraint {
            ValueConstraint::Facet(facet) => facet,
            constraint => {
                let stems = to_stems(constraint).ok_or_else(|| show_unsupported(constraint))?;
                if base.is_some() {
                    return Err("a stem with a datatype or a node kind".to_owned());
                }
                let iris = stems.iter().map(|stem| match stem {
                    Stem::Iri(iri) => Some(self.show(iri)),
                    _ => None,
                });
                let languages = stems.iter().map(|stem| match stem {
                    Stem::Language(lang) => Some(lang.as_str().to_owned()),
                    _ => None,
                });
                return match (iris.collect::<Option<_>>(), languages.collect::<Option<_>>()) {
                    (Some(iris), _) => Ok(Tap::IRIStem(iris)),
                    (_, Some(languages)) => Ok(Tap::LanguageTag(languages)),
                    _ => Err(show_unsupported(constraint)),
                };
            },
        };
        let length = |n: u32| usize::try_from(n).map_err(|e| e.to_string());
        let unsupported = || Err(format!("the facet {facet}"));
        Ok(match facet {
            Facet::Pattern(pattern) if pattern.flags().is_some() => return unsupported(),
            Facet::Pattern(pattern) => Tap::pattern(pattern.regex()),
            Facet::MinLength(n) => Tap::MinLength(length(*n)?),
            Facet::MaxLength(n) => Tap::MaxLength(length(*n)?),
            Facet::MinInclusive(bound) => Tap::MinInclusive(to_number(bound)?),
            Facet::MinExclusive(bound) => Tap::MinExclusive(to_number(bound)?),
            Facet::MaxInclusive(bound) => Tap::MaxInclusive(to_number(bound)?),
            Facet::MaxExclusive(bound) => Tap::MaxExclusive(to_number(bound)?),
            Facet::TotalDigits(_) | Facet::FractionDigits(_) => return unsupported(),
        })
    }

    fn datatype_id(&self, datatype: &IriS) -> DatatypeId {
        DatatypeId::new(&self.show(datatype), 0)
    }

    fn show_label(&self, label: &ShapeLabel) -> Obstructed<String> {
        match label {
            ShapeLabel::Iri(iri) => Ok(self.show(iri)),
            ShapeLabel::BNode(_) => Err(format!("a shape without an IRI: {label}")),
        }
    }

    fn show(&self, iri: &IriS) -> String {
        let is_simple = |name: &String| {
            let resolved = name
                .split_once(':')
                .map(|(p, l)| self.prefixmap.resolve_prefix_local(p, l));
            !name.contains(['|', ' ']) && matches!(resolved, Some(Ok(resolved)) if resolved == *iri)
        };
        let name = self.prefixmap.qualify_optional(iri).filter(is_simple);
        name.unwrap_or_else(|| format!("<{iri}>"))
    }
}

/// The node types and the datatypes of the values.
struct Base<'a> {
    node_types: Vec<BasicNodeType>,
    datatypes: Vec<&'a IriS>,
}

impl<'a> Base<'a> {
    fn new(constraint: &'a ValueConstraint) -> Option<Self> {
        let mut base = Base {
            node_types: Vec::new(),
            datatypes: Vec::new(),
        };
        let constraints = match constraint {
            ValueConstraint::Or(constraints) => constraints.iter().collect(),
            constraint => vec![constraint],
        };
        for constraint in constraints {
            match constraint {
                ValueConstraint::Datatype(datatype) => base.datatypes.push(datatype),
                ValueConstraint::NodeKind(node_kind) if *node_kind != NodeKind::TripleTerm => {
                    for node_type in to_node_types(*node_kind) {
                        if !base.node_types.contains(&node_type) {
                            base.node_types.push(node_type);
                        }
                    }
                },
                _ => return None,
            }
        }
        if !base.datatypes.is_empty() {
            // `xsd:string OR LITERAL` is not a list of datatypes
            if base.node_types.contains(&BasicNodeType::Literal) {
                return None;
            }
            base.node_types.push(BasicNodeType::Literal);
        }
        Some(base)
    }

    fn accepts(&self, value: &Value) -> bool {
        match value {
            Value::Iri(_) => self.node_types.contains(&BasicNodeType::Iri),
            Value::Literal(literal) => {
                self.node_types.contains(&BasicNodeType::Literal)
                    && (self.datatypes.is_empty() || self.datatypes.contains(&literal.datatype()))
            },
            Value::TripleTerm(_) => false,
        }
    }

    fn write(&self, writer: &TapWriter, statement: &mut TapStatement) {
        statement.set_value_nodetype(&match &self.node_types[..] {
            [node_type] => NodeType::Basic(node_type.clone()),
            node_types => NodeType::Or(node_types.to_vec()),
        });
        let datatypes: Vec<_> = self.datatypes.iter().map(|d| writer.datatype_id(d)).collect();
        statement.set_value_datatype(&datatypes);
    }
}

fn to_node_types(node_kind: NodeKind) -> Vec<BasicNodeType> {
    use BasicNodeType::{BNode, Iri, Literal};
    match node_kind {
        NodeKind::Iri => vec![Iri],
        NodeKind::BNode => vec![BNode],
        NodeKind::Literal => vec![Literal],
        NodeKind::NonLiteral => vec![Iri, BNode],
        NodeKind::BNodeOrLiteral => vec![BNode, Literal],
        NodeKind::IriOrLiteral => vec![Iri, Literal],
        NodeKind::TripleTerm => Vec::new(),
    }
}

/// The labels, if the values conform to one of some shapes.
fn to_references(constraint: &ValueConstraint) -> Option<Vec<&ShapeLabel>> {
    match constraint {
        ValueConstraint::Ref(label) => Some(vec![label]),
        ValueConstraint::Or(constraints) => {
            let labels = constraints.iter().map(|constraint| match constraint {
                ValueConstraint::Ref(label) => Some(label),
                _ => None,
            });
            labels.collect()
        },
        _ => None,
    }
}

fn to_stems(constraint: &ValueConstraint) -> Option<Vec<&Stem>> {
    match constraint {
        ValueConstraint::Stem(stem) => Some(vec![stem]),
        ValueConstraint::Or(constraints) => {
            let stems = constraints.iter().map(|constraint| match constraint {
                ValueConstraint::Stem(stem) => Some(stem),
                _ => None,
            });
            stems.collect()
        },
        _ => None,
    }
}

fn to_number(bound: &Bound) -> Obstructed<Number> {
    let literal = bound.literal();
    let number = literal.lexical_form().parse::<Number>().ok();
    // A profile keeps the numbers as 64 bits
    let is_exact = |number: &Number| bound.number().is_some() && number.to_string() == literal.lexical_form();
    number
        .filter(is_exact)
        .ok_or_else(|| format!("the bound {literal}, which is not a number of 64 bits"))
}

/// The kind of a path that is not a predicate.
pub(crate) fn show_path_kind(path: &Path) -> &'static str {
    match path {
        Path::Inverse(_) => "an inverse path",
        Path::NonAsserted(_) => "the non-asserted triples",
        _ => "a property path",
    }
}

fn show_unsupported(constraint: &ValueConstraint) -> String {
    match constraint {
        ValueConstraint::Class(class) => format!("the class {class}"),
        ValueConstraint::Language(lang) => format!("the exact language @{lang}"),
        ValueConstraint::Shape(_) => "a shape inside another shape".to_owned(),
        constraint => format!("the constraint {constraint}"),
    }
}

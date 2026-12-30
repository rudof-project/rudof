//! Conversions between CoShaMo and SHACL.

use crate::counting::{Count, are_repeated_properties, translate};
use crate::shacl_triples::{core_reifiers, forbidden_paths, needs_node_shape};
use crate::{
    Annotations, Bound, Cardinality, CoShaMo, CoShaMoError, ConversionOptions, Facet, Literal, NodeKind, Obstacle,
    OrderedSet, Path, Pattern, Property, ReifierBlock, SetConstraint, Shape, ShapeLabel, Stem, TripleExpr, TripleValue,
    Value, ValueConstraint,
};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfVocabulary, RdfsVocab, ShaclNodeExprVocab, SparqlVocab};
use shacl::ast::{ASTComponent, ASTNodeShape, ASTPropertyShape, ASTSchema, ASTShape, ReifierInfo};
use shacl::ir::{
    Conditions, IRComponent, IRNodeExpr, IRNodeShape, IRPropertyShape, IRSchema, IRShape, IRTarget, OrderValue,
    ShapeLabelIdx,
};
use shacl::types::{LanguageRange, MessageMap, Severity, Target};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::mem::discriminant;

type Result<T> = std::result::Result<T, CoShaMoError>;

/// Converts SHACL shapes graphs to CoShaMo.
#[derive(Clone, Debug, Default)]
pub struct Shacl2CoShaMo {
    options: ConversionOptions,
}

impl Shacl2CoShaMo {
    pub fn new(options: ConversionOptions) -> Self {
        Shacl2CoShaMo { options }
    }

    pub fn convert(&self, schema: &IRSchema) -> Result<CoShaMo> {
        self.options.unsupported_if(!schema.rules().is_empty(), "SHACL rules")?;

        let inlined = InlinedShapes::new(schema);
        let mut shapes = Vec::new();
        for (id, shape) in schema.iter() {
            let is_in = |set: &HashSet<ShapeLabelIdx>| schema.get_idx(id).is_some_and(|idx| set.contains(idx));
            let has_label = match shape {
                IRShape::NodeShape(_) => !is_in(&inlined.inlined),
                // Its targets need a label, also if another shape has it
                IRShape::PropertyShape(ps) => !is_in(&inlined.used) || !ps.targets().is_empty(),
            };
            if has_label {
                shapes.push((convert_label(id)?, shape));
            }
        }

        // The shapes graph has no order
        shapes.sort_by(|(a, _), (b, _)| a.cmp(b));
        let mut coshamo = CoShaMo::new().with_prefixmap(schema.prefix_map().clone());
        for (label, shape) in shapes {
            coshamo.add_shape(label, self.convert_labelled_shape(shape, schema, &inlined)?)?;
        }
        Ok(coshamo)
    }

    /// Converts one shape of `schema`. A property shape becomes a shape with one property.
    pub fn convert_shape(&self, shape: &IRShape, schema: &IRSchema) -> Result<Shape> {
        self.convert_labelled_shape(shape, schema, &InlinedShapes::new(schema))
    }

    fn convert_labelled_shape(&self, shape: &IRShape, schema: &IRSchema, inlined: &InlinedShapes) -> Result<Shape> {
        match shape {
            IRShape::NodeShape(ns) => Ok(self
                .convert_node_shape(ns, schema, inlined)?
                .with_annotations(convert_annotations(ns.name(), ns.description()))),
            IRShape::PropertyShape(ps) => {
                if is_deactivated(ps.deactivated())? {
                    return Ok(Shape::new());
                }
                check_conditions(ps.conditions())?;
                self.check_annotations(ps.annotations())?;
                let target_classes = self.convert_targets(ps.targets())?;
                let property = self.convert_property_shapes([ps.as_ref()], false, &[], schema, inlined)?;
                Ok(Shape::from(property).with_target_classes(target_classes))
            },
        }
    }

    fn convert_node_shape(&self, shape: &IRNodeShape, schema: &IRSchema, inlined: &InlinedShapes) -> Result<Shape> {
        let options = &self.options;
        if is_deactivated(shape.deactivated())? {
            return Ok(Shape::new());
        }
        check_conditions(shape.conditions())?;
        self.check_annotations(shape.annotations())?;
        let target_classes = self.convert_targets(shape.targets())?;
        options.unsupported_info_if(*shape.severity() != Severity::Violation, "sh:severity")?;
        options.unsupported_info_if(shape.message().is_some(), "sh:message")?;

        let (mut constraints, others) = self.convert_components(shape.components(), schema, inlined)?;
        // The focus node is the only value
        constraints.extend(required_values(shape.components())?);
        let set_constraints = shape.components().iter().filter_map(convert_set_constraint);
        let set_constraints = set_constraints.map(|constraint| format!("sh:{}", constraint.name()));
        for other in others.into_iter().chain(set_constraints) {
            options.unsupported(&format!("{other} in a node shape"))?;
        }
        let is_qualified = |c: &IRComponent| matches!(c, IRComponent::QualifiedValueShape(_));
        options.unsupported_if(
            shape.components().iter().any(is_qualified),
            "sh:qualifiedValueShape in a node shape",
        )?;
        let properties = self.convert_properties(
            shape.property_shapes(),
            self.is_closed(shape.components())?,
            shape.components(),
            schema,
            inlined,
        )?;
        let constraint = ValueConstraint::and(constraints.into_iter().chain([properties]));
        Ok(Shape::from(constraint).with_target_classes(target_classes))
    }

    fn is_closed(&self, components: &[IRComponent]) -> Result<bool> {
        let closed = components.iter().find_map(|component| match component {
            IRComponent::Closed(closed) => Some(closed),
            _ => None,
        });
        let by_types = closed.is_some_and(|closed| closed.by_types());
        self.options.unsupported_if(by_types, "sh:closed sh:ByTypes")?;
        Ok(!by_types && closed.is_some_and(|closed| closed.is_closed()))
    }

    fn convert_targets(&self, targets: &[IRTarget]) -> Result<Vec<IriS>> {
        let mut classes = BTreeSet::new();
        for target in targets {
            match target {
                Target::Class(Object::Iri(class)) | Target::ImplicitClass(Object::Iri(class)) => {
                    classes.insert(class.clone());
                },
                Target::Node(_)
                | Target::SubjectsOf(_)
                | Target::ObjectsOf(_)
                | Target::Where(_)
                | Target::Shape(_) => {
                    self.options
                        .unsupported_info_if(true, "SHACL targets that are not classes")?;
                },
                _ => self.options.unsupported("malformed SHACL targets")?,
            }
        }
        Ok(classes.into_iter().collect())
    }

    /// Converts the values of `sh:property` and `sh:closed` of a node shape or a property shape.
    fn convert_properties(
        &self,
        property_shapes: &[ShapeLabelIdx],
        closed: bool,
        components: &[IRComponent],
        schema: &IRSchema,
        inlined: &InlinedShapes,
    ) -> Result<ValueConstraint> {
        let property_shapes = property_shapes
            .iter()
            .map(|idx| match schema.get_shape_from_idx(idx) {
                Some(IRShape::PropertyShape(ps)) => Ok(ps.as_ref()),
                _ => Err(CoShaMoError::ShaclError {
                    error: "a value of sh:property is not a property shape".to_owned(),
                }),
            })
            .collect::<Result<Vec<_>>>()?;
        self.convert_property_shapes(property_shapes, closed, components, schema, inlined)
    }

    fn convert_property_shapes<'a>(
        &self,
        property_shapes: impl IntoIterator<Item = &'a IRPropertyShape>,
        closed: bool,
        components: &[IRComponent],
        schema: &IRSchema,
        inlined: &InlinedShapes,
    ) -> Result<ValueConstraint> {
        let any = || Property::new(ValueConstraint::Any, Cardinality::ANY);
        let mut properties: BTreeMap<Path, Property> = BTreeMap::new();
        let mut qualified: BTreeMap<Path, Vec<Property>> = BTreeMap::new();
        let mut converted = Vec::new();
        let mut has_order = false;
        for ps in property_shapes {
            if is_deactivated(ps.deactivated())? {
                // A closed shape allows its predicate
                if closed
                    && let Some(path) = convert_path(ps.path())
                    && path.is_predicate()
                {
                    properties.entry(path).or_insert_with(any);
                }
                continue;
            }
            check_conditions(ps.conditions())?;
            self.check_annotations(ps.annotations())?;
            has_order |= ps.order().is_some();
            let order = ps.order().map(OrderValue::to_decimal).unwrap_or_default();
            converted.push((order, self.convert_property_shape(ps, schema, inlined)?));
        }
        // Without sh:order, the shapes graph has no order
        converted.sort_by_cached_key(|(_, (path, ..))| path.to_string());
        converted.sort();
        let order: Vec<_> = converted.iter().map(|(_, (path, ..))| path.clone()).collect();
        for (_, (path, property, counts)) in converted {
            if !counts.is_empty() {
                qualified.entry(path.clone()).or_default().extend(counts);
            }
            // The values satisfy all the property shapes with the same path
            let property = match properties.remove(&path) {
                Some(previous) => previous.and(property),
                None => property,
            };
            properties.insert(path, property);
        }
        if closed {
            for component in components {
                if let IRComponent::Closed(closed) = component {
                    let ignored: BTreeSet<_> = closed.ignored_properties().iter().collect();
                    for predicate in ignored {
                        properties.entry(predicate.clone().into()).or_insert_with(any);
                    }
                }
            }
        }
        let mut shape = Shape::new().with_closed(closed);
        for (path, mut counts) in qualified {
            let mut all = properties.get(&path).cloned().unwrap_or_else(any);
            let repeated = are_repeated_properties(&all, &counts);
            if !repeated {
                counts.retain(|count| {
                    let min = count.cardinality().min();
                    let is_every_value = min > 0 && all.cardinality().max() == Some(min);
                    if is_every_value {
                        let every = Property::new(count.value().clone(), Cardinality::new(min, Some(min)));
                        all = all.clone().and(every);
                        properties.insert(path.clone(), all.clone());
                    }
                    !is_every_value
                });
            }
            let set_constraints = all.set_constraints().clone();
            if repeated && !set_constraints.is_empty() {
                // The counts have the rest of the property
                properties.insert(path.clone(), any().with_set_constraints(set_constraints));
            } else if repeated || all == any() {
                properties.remove(&path);
            }
            let to_expression = |property| TripleExpr::Property(path.clone(), property);
            if repeated {
                let expressions = counts.into_iter().map(to_expression);
                shape.add_triple_expr(TripleExpr::each_of(expressions, Cardinality::ONE));
            } else {
                for count in counts {
                    // The other values do not satisfy the constraint. Without a maximum, they may.
                    let others = match count.cardinality().max() {
                        Some(_) => count.value().clone().negate(),
                        None => ValueConstraint::Any,
                    };
                    let members = [count, Property::new(others, Cardinality::ANY)].map(to_expression);
                    shape.add_triple_expr(TripleExpr::each_of(members, Cardinality::ONE));
                }
            }
        }
        for (path, property) in properties {
            shape.add_property(path, property);
        }
        if has_order {
            shape.sort_properties(&order);
            Ok(shape.into())
        } else {
            Ok(shape.without_order().into())
        }
    }

    /// The path, the property, and the constraints that only some of the values satisfy, with
    /// the number of these values.
    fn convert_property_shape(
        &self,
        shape: &IRPropertyShape,
        schema: &IRSchema,
        inlined: &InlinedShapes,
    ) -> Result<(Path, Property, Vec<Property>)> {
        let options = &self.options;
        let path = convert_path(shape.path()).ok_or_else(|| CoShaMoError::ShaclError {
            error: format!("an empty property path: {}", shape.path()),
        })?;
        options.unsupported_if(shape.values().is_some(), "sh:values")?;
        options.unsupported_info_if(shape.default_value().is_some(), "sh:defaultValue")?;
        options.unsupported_info_if(*shape.severity() != Severity::Violation, "sh:severity")?;
        options.unsupported_info_if(shape.message().is_some(), "sh:message")?;
        options.unsupported_info_if(shape.group().is_some(), "sh:group")?;

        // Without sh:minCount and sh:maxCount, any number of values is valid
        let mut min = 0;
        let mut max = None;
        for component in shape.components() {
            match component {
                IRComponent::MinCount(c) => min = count(c.min_count())?,
                IRComponent::MaxCount(c) => max = Some(count(c.max_count())?),
                _ => {},
            }
        }
        let cardinality = Cardinality::new(min, max);
        let annotations = convert_annotations(shape.name(), shape.description());
        if options.ignore_value_constraints() {
            let property = Property::new(ValueConstraint::Any, cardinality).with_annotations(annotations);
            return Ok((path, property, Vec::new()));
        }

        let (mut constraints, others) = self.convert_components(shape.components(), schema, inlined)?;
        constraints.push(self.convert_properties(
            shape.property_shapes(),
            self.is_closed(shape.components())?,
            shape.components(),
            schema,
            inlined,
        )?);
        let value = ValueConstraint::and(constraints);
        let mut qualified = self.convert_qualified(shape.components(), schema, inlined)?;
        let required = required_values(shape.components())?.into_iter();
        qualified.extend(required.map(|value| Property::new(value, Cardinality::ONE)));
        let set_constraints: Vec<_> = shape.components().iter().filter_map(convert_set_constraint).collect();
        if let Some(other) = others.first() {
            if value.is_any() && qualified.is_empty() && set_constraints.is_empty() {
                return Err(CoShaMoError::not_implemented(format!("{other} in a property shape")));
            }
            options.unsupported(&format!("{other} in a property shape"))?;
        }
        // Without a cardinality in the block, a triple can have any number of reifiers
        let info = shape.reifier_info().filter(|info| !info.reifier_shape().is_empty());
        let reifiers = info.map(|info| {
            let shapes = info.reifier_shape().iter();
            let shapes = shapes.map(|idx| self.convert_reference(idx, schema, inlined));
            Ok::<_, CoShaMoError>(ReifierBlock {
                reifier: ValueConstraint::and(shapes.collect::<Result<Vec<_>>>()?),
                cardinality: Cardinality::new(info.reification_required().into(), None),
            })
        });
        let property = Property::new(value, cardinality)
            .with_reifiers(reifiers.transpose()?)
            .with_set_constraints(set_constraints)
            .with_annotations(annotations);
        if property == Property::new(ValueConstraint::Any, Cardinality::ANY) {
            // Only the qualified values stay in the model
            let qualified = qualified.into_iter();
            let qualified = qualified.map(|p| p.with_annotations(property.annotations().clone()));
            let qualified = qualified.collect();
            return Ok((path, property, qualified));
        }
        Ok((path, property, qualified))
    }

    /// Converts the values of `sh:qualifiedValueShape`.
    fn convert_qualified(
        &self,
        components: &[IRComponent],
        schema: &IRSchema,
        inlined: &InlinedShapes,
    ) -> Result<Vec<Property>> {
        let mut qualified = Vec::new();
        for component in components {
            let IRComponent::QualifiedValueShape(component) = component else {
                continue;
            };
            let min = component.qualified_min_count().map_or(Ok(0), qualified_count)?;
            let max = component.qualified_max_count().map(qualified_count).transpose()?;
            let mut constraints = vec![self.convert_reference(component.shape(), schema, inlined)?];
            for sibling in component.siblings() {
                constraints.push(self.convert_reference(sibling, schema, inlined)?.negate());
            }
            let cardinality = Cardinality::new(min, max);
            if cardinality != Cardinality::ANY {
                qualified.push(Property::new(ValueConstraint::and(constraints), cardinality));
            }
        }
        Ok(qualified)
    }

    /// The constraints on each value node, and the names of the components that the model does not
    /// have. It does not include the cardinality, `sh:closed`, `sh:hasValue`,
    /// `sh:qualifiedValueShape` and the constraints of [`convert_set_constraint`].
    /// The model has no information about one constraint.
    fn check_annotations(&self, annotations: &shacl::types::Annotations<IRNodeExpr>) -> Result<()> {
        if annotations.deactivated().next().is_some() {
            return Err(CoShaMoError::not_implemented("sh:deactivated in a constraint"));
        }
        let information = !annotations.is_empty();
        self.options
            .unsupported_info_if(information, "sh:severity or sh:message in a constraint")
    }

    fn convert_components(
        &self,
        components: &[IRComponent],
        schema: &IRSchema,
        inlined: &InlinedShapes,
    ) -> Result<(Vec<ValueConstraint>, Vec<String>)> {
        let convert = |idx: &ShapeLabelIdx| self.convert_reference(idx, schema, inlined);
        let convert_all = |shapes: &[ShapeLabelIdx]| shapes.iter().map(convert).collect::<Result<Vec<_>>>();
        let mut constraints = Vec::new();
        let mut others = Vec::new();
        for component in components {
            if convert_set_constraint(component).is_some() {
                continue;
            }
            constraints.push(match component {
                IRComponent::MinCount(_)
                | IRComponent::MaxCount(_)
                | IRComponent::UniqueLang(_)
                | IRComponent::Closed(_)
                | IRComponent::Deactivated(_)
                | IRComponent::HasValue(_)
                | IRComponent::QualifiedValueShape(_) => continue,
                IRComponent::Datatype(d) => {
                    ValueConstraint::or(d.datatypes().iter().cloned().map(ValueConstraint::Datatype))
                },
                IRComponent::NodeKind(nk) => {
                    let kinds = nk.node_kinds().iter().map(convert_node_kind);
                    ValueConstraint::or(
                        kinds
                            .map(|kind| Ok(ValueConstraint::NodeKind(kind?)))
                            .collect::<Result<Vec<_>>>()?,
                    )
                },
                IRComponent::In(set) => ValueConstraint::Values(convert_values(set.values())?),
                IRComponent::LanguageIn(component) => {
                    let langs = component.langs().iter().map(convert_language_range);
                    ValueConstraint::or(langs.collect::<Result<Vec<_>>>()?)
                },
                IRComponent::MinLength(c) => ValueConstraint::Facet(Facet::MinLength(length(c.min_length())?)),
                IRComponent::MaxLength(c) => ValueConstraint::Facet(Facet::MaxLength(length(c.max_length())?)),
                IRComponent::Pattern(p) => {
                    let flags = p.flags().map_or("", String::as_str);
                    ValueConstraint::Facet(Facet::Pattern(Pattern::new(p.pattern(), flags)?))
                },
                IRComponent::MinInclusive(c) => ValueConstraint::Facet(Facet::MinInclusive(bound(c.min_inclusive())?)),
                IRComponent::MinExclusive(c) => ValueConstraint::Facet(Facet::MinExclusive(bound(c.min_exclusive())?)),
                IRComponent::MaxInclusive(c) => ValueConstraint::Facet(Facet::MaxInclusive(bound(c.max_inclusive())?)),
                IRComponent::MaxExclusive(c) => ValueConstraint::Facet(Facet::MaxExclusive(bound(c.max_exclusive())?)),
                IRComponent::Class(class) => {
                    let classes = class.classes().iter().map(|class| match class {
                        Object::Iri(class) => Some(ValueConstraint::Class(class.clone())),
                        _ => None,
                    });
                    let Some(classes) = classes.collect::<Option<Vec<_>>>() else {
                        others.push("sh:class with a value that is not an IRI".to_owned());
                        continue;
                    };
                    ValueConstraint::or(classes)
                },
                IRComponent::Node(node) => convert(node.shape())?,
                IRComponent::Not(not) => convert(not.shape())?.negate(),
                IRComponent::And(and) => ValueConstraint::and(convert_all(and.shapes())?),
                IRComponent::Or(or) => ValueConstraint::or(convert_all(or.shapes())?),
                IRComponent::Xone(xone) => exactly_one(&convert_all(xone.shapes())?),
                other => {
                    others.push(component_name(other));
                    continue;
                },
            });
        }
        // The components of a shape have no order
        constraints.sort();
        Ok((find_stem(constraints), others))
    }

    /// Converts a shape that another shape refers to, for example with `sh:node` or `sh:or`.
    fn convert_reference(
        &self,
        idx: &ShapeLabelIdx,
        schema: &IRSchema,
        inlined: &InlinedShapes,
    ) -> Result<ValueConstraint> {
        match schema.get_shape_from_idx(idx) {
            Some(IRShape::NodeShape(ns)) if inlined.contains(idx) => {
                let has_annotations = ns.name().is_some() || ns.description().is_some();
                self.options
                    .unsupported_info_if(has_annotations, "sh:name and sh:description in a shape without a label")?;
                Ok(self.convert_node_shape(ns, schema, inlined)?.into())
            },
            Some(IRShape::NodeShape(ns)) => Ok(ValueConstraint::Ref(convert_label(ns.id())?)),
            Some(IRShape::PropertyShape(_)) if !inlined.contains(idx) => {
                Err(CoShaMoError::not_implemented("recursive SHACL property shapes"))
            },
            // The model has no labels for property shapes
            Some(IRShape::PropertyShape(_)) => {
                self.convert_properties(std::slice::from_ref(idx), false, &[], schema, inlined)
            },
            None => Err(CoShaMoError::ShaclError {
                error: "a reference to a shape that does not exist".to_owned(),
            }),
        }
    }
}

fn convert_annotations(name: Option<&MessageMap>, description: Option<&MessageMap>) -> Annotations {
    let mut annotations = Annotations::new();
    for (predicate, messages) in [
        (RdfsVocab::rdfs_label(), name),
        (RdfsVocab::rdfs_comment(), description),
    ] {
        // The map has no order
        let messages: BTreeMap<_, _> = messages.into_iter().flat_map(MessageMap::iter).collect();
        for (lang, text) in messages {
            let literal = match lang {
                Some(lang) => Literal::lang_string(text, lang.clone()),
                None => Literal::string(text),
            };
            annotations.add(predicate.clone(), Value::Literal(literal));
        }
    }
    annotations
}

/// The values of `sh:name` or `sh:description`. There is at most one in each language.
fn to_messages(annotations: &Annotations, predicate: &IriS) -> Option<MessageMap> {
    let mut messages: Option<MessageMap> = None;
    for value in annotations.values(predicate) {
        let Value::Literal(literal) = value else { continue };
        let map = messages.take().unwrap_or_default();
        let first = map.get(literal.lang()).cloned();
        let text = first.unwrap_or_else(|| literal.lexical_form().to_owned());
        messages = Some(map.with_message(literal.lang().cloned(), text));
    }
    messages
}

/// `sh:pattern "^a"` with `sh:nodeKind` can be a stem.
fn find_stem(mut constraints: Vec<ValueConstraint>) -> Vec<ValueConstraint> {
    let node_kind = constraints.iter().find_map(|constraint| match constraint {
        ValueConstraint::NodeKind(node_kind) => Some(*node_kind),
        _ => None,
    });
    let pattern = constraints.iter().find_map(|constraint| match constraint {
        ValueConstraint::Facet(Facet::Pattern(pattern)) => Some(pattern),
        _ => None,
    });
    let stem = node_kind
        .zip(pattern)
        .and_then(|(nk, pattern)| Stem::from_pattern(nk, pattern));
    if let Some(stem) = stem {
        constraints.retain(|c| {
            !matches!(
                c,
                ValueConstraint::NodeKind(_) | ValueConstraint::Facet(Facet::Pattern(_))
            )
        });
        constraints.push(stem.into());
    }
    constraints
}

/// The model has no shapes that apply only to some nodes.
fn check_conditions(conditions: &Conditions) -> Result<()> {
    if conditions.is_empty() {
        Ok(())
    } else {
        Err(CoShaMoError::not_implemented("sh:condition"))
    }
}

/// A deactivated shape accepts every node. The value of an expression can depend on the data.
fn is_deactivated(deactivated: Option<&IRNodeExpr>) -> Result<bool> {
    let Some(expr) = deactivated else {
        return Ok(false);
    };
    match expr.as_constant() {
        // The validator does not accept "1"^^xsd:boolean
        Some(Object::Literal(literal)) => Ok(literal.as_bool() == Some(true) && literal.lexical_form() == "true"),
        Some(_) => Ok(false),
        None => Err(CoShaMoError::not_implemented("sh:deactivated with a node expression")),
    }
}

fn convert_path(path: &SHACLPath) -> Option<Path> {
    match path {
        SHACLPath::Predicate { pred } => Some(Path::Predicate(pred.clone())),
        SHACLPath::Inverse { path } => convert_path(path).map(Path::inverse),
        SHACLPath::Sequence { paths } if !paths.is_empty() => Some(Path::sequence(
            paths.iter().map(convert_path).collect::<Option<Vec<_>>>()?,
        )),
        SHACLPath::Alternative { paths } if !paths.is_empty() => Some(Path::alternative(
            paths.iter().map(convert_path).collect::<Option<Vec<_>>>()?,
        )),
        SHACLPath::ZeroOrMore { path } => convert_path(path).map(Path::zero_or_more),
        SHACLPath::OneOrMore { path } => convert_path(path).map(Path::one_or_more),
        SHACLPath::ZeroOrOne { path } => convert_path(path).map(Path::zero_or_one),
        SHACLPath::Sequence { .. } | SHACLPath::Alternative { .. } => None,
    }
}

/// `sh:uniqueLang` and the constraints that compare the values with the ones of another path.
fn convert_set_constraint(component: &IRComponent) -> Option<SetConstraint> {
    Some(match component {
        IRComponent::UniqueLang(component) if component.unique_lang() => SetConstraint::UniqueLang,
        IRComponent::Equals(component) => SetConstraint::Equals(component.path().pred()?.clone()),
        IRComponent::Disjoint(component) => SetConstraint::Disjoint(component.path().pred()?.clone()),
        IRComponent::LessThan(component) => SetConstraint::LessThan(component.path().pred()?.clone()),
        IRComponent::LessThanOrEquals(component) => SetConstraint::LessThanOrEquals(component.path().pred()?.clone()),
        IRComponent::SubsetOf(component) => SetConstraint::SubsetOf(convert_path(component.path())?),
        _ => return None,
    })
}

fn to_set_component(constraint: &SetConstraint) -> Result<ASTComponent> {
    let path = |iri: &IriS| SHACLPath::iri(iri.clone());
    Ok(match constraint {
        SetConstraint::UniqueLang => ASTComponent::UniqueLang(true),
        SetConstraint::Equals(predicate) => ASTComponent::Equals(path(predicate)),
        SetConstraint::Disjoint(predicate) => ASTComponent::Disjoint(path(predicate)),
        SetConstraint::LessThan(predicate) => ASTComponent::LessThan(path(predicate)),
        SetConstraint::LessThanOrEquals(predicate) => ASTComponent::LessThanOrEquals(path(predicate)),
        SetConstraint::SubsetOf(path) => ASTComponent::SubsetOf(to_shacl_path(path)?),
    })
}

fn convert_language_range(range: &LanguageRange) -> Result<ValueConstraint> {
    if range.is_any() {
        let lang_string = IriS::new_unchecked(RdfVocab::RDF_LANG_STRING);
        return Ok(ValueConstraint::Datatype(lang_string));
    }
    let lang = range.as_lang().ok_or_else(|| CoShaMoError::ShaclError {
        error: format!("a value of sh:languageIn is not a language tag: {range:?}"),
    })?;
    Ok(Stem::Language(lang).into())
}

/// The values of `sh:hasValue`.
fn required_values(components: &[IRComponent]) -> Result<Vec<ValueConstraint>> {
    let values = components.iter().filter_map(|component| match component {
        IRComponent::HasValue(component) => Some(component.value().clone()),
        _ => None,
    });
    values
        .map(|value| Ok(ValueConstraint::Values(convert_values(&[value])?)))
        .collect()
}

/// ShEx has no `sh:xone`: a value satisfies one of the constraints, and none of the others.
fn exactly_one(constraints: &[ValueConstraint]) -> ValueConstraint {
    ValueConstraint::or((0..constraints.len()).map(|selected| {
        ValueConstraint::and(constraints.iter().enumerate().map(|(i, constraint)| {
            if i == selected {
                constraint.clone()
            } else {
                constraint.clone().negate()
            }
        }))
    }))
}

/// The shapes that the model represents without a label, inside the shapes that refer to them.
struct InlinedShapes {
    inlined: HashSet<ShapeLabelIdx>,
    /// The shapes that other shapes refer to.
    used: HashSet<ShapeLabelIdx>,
}

impl InlinedShapes {
    fn new(schema: &IRSchema) -> Self {
        let mut references: HashMap<ShapeLabelIdx, usize> = HashMap::new();
        for (_, shape) in schema.iter() {
            for idx in shape
                .components()
                .iter()
                .flat_map(referenced_shapes)
                .chain(reifier_shapes(shape))
            {
                *references.entry(idx).or_default() += 1;
            }
        }
        let ids: Vec<ShapeLabelIdx> = schema
            .iter()
            .filter_map(|(id, _)| schema.get_idx(id).copied())
            .collect();
        let is_node_shape = |idx: &ShapeLabelIdx| matches!(schema.get_shape_from_idx(idx), Some(IRShape::NodeShape(_)));
        let is_candidate = |idx: &ShapeLabelIdx| match schema.get_shape_from_idx(idx) {
            // With several references, a label avoids the copies
            Some(IRShape::NodeShape(ns)) => {
                matches!(ns.id(), Object::BlankNode(_)) && ns.targets().is_empty() && references.get(idx) == Some(&1)
            },
            Some(IRShape::PropertyShape(_)) => true,
            None => false,
        };
        let candidates: HashSet<ShapeLabelIdx> = ids.into_iter().filter(is_candidate).collect();
        // A shape that contains itself needs a label. The node shapes go first, because a property
        // shape can be inside a recursive node shape.
        let (node_shapes, property_shapes): (HashSet<_>, HashSet<_>) =
            candidates.iter().partition(|c| is_node_shape(c));
        let node_shapes = node_shapes
            .into_iter()
            .filter(|idx| !is_recursive(idx, &candidates, schema));
        let candidates: HashSet<ShapeLabelIdx> = node_shapes.chain(property_shapes).collect();
        let is_inlined = |idx: &ShapeLabelIdx| is_node_shape(idx) || !is_recursive(idx, &candidates, schema);
        let inlined = candidates.iter().copied().filter(is_inlined).collect();
        let mut used: HashSet<ShapeLabelIdx> = references.keys().copied().collect();
        for (_, shape) in schema.iter() {
            used.extend(match shape {
                IRShape::NodeShape(ns) => ns.property_shapes(),
                IRShape::PropertyShape(ps) => ps.property_shapes(),
            });
        }
        InlinedShapes { inlined, used }
    }

    fn contains(&self, idx: &ShapeLabelIdx) -> bool {
        self.inlined.contains(idx)
    }
}

/// True if a shape refers to itself through the shapes in `inlined`.
fn is_recursive(idx: &ShapeLabelIdx, inlined: &HashSet<ShapeLabelIdx>, schema: &IRSchema) -> bool {
    let mut visited = HashSet::new();
    let mut pending = vec![*idx];
    while let Some(next) = pending.pop() {
        let Some(shape) = schema.get_shape_from_idx(&next) else {
            continue;
        };
        let property_shapes = match shape {
            IRShape::NodeShape(ns) => ns.property_shapes(),
            IRShape::PropertyShape(ps) => ps.property_shapes(),
        };
        let components = shape.components().iter().flat_map(referenced_shapes);
        let children = components.chain(property_shapes.iter().copied());
        for child in children.chain(reifier_shapes(shape)) {
            if child == *idx {
                return true;
            }
            if inlined.contains(&child) && visited.insert(child) {
                pending.push(child);
            }
        }
    }
    false
}

fn reifier_shapes(shape: &IRShape) -> impl Iterator<Item = ShapeLabelIdx> {
    let info = shape.reifier_info().into_iter();
    info.flat_map(|info| info.reifier_shape().iter().copied())
}

fn referenced_shapes(component: &IRComponent) -> Vec<ShapeLabelIdx> {
    match component {
        IRComponent::Node(node) => vec![*node.shape()],
        IRComponent::Not(not) => vec![*not.shape()],
        IRComponent::And(and) => and.shapes().clone(),
        IRComponent::Or(or) => or.shapes().clone(),
        IRComponent::Xone(xone) => xone.shapes().clone(),
        IRComponent::QualifiedValueShape(qualified) => {
            let siblings = qualified.siblings().iter().copied();
            siblings.chain([*qualified.shape()]).collect()
        },
        _ => Vec::new(),
    }
}

fn length(n: isize) -> Result<u32> {
    u32::try_from(n).map_err(|_| CoShaMoError::not_implemented(format!("the SHACL length {n}")))
}

fn bound(literal: &ConcreteLiteral) -> Result<Bound> {
    Ok(Bound::new(Literal::from_concrete(literal, &PrefixMap::new())?))
}

fn convert_values(values: &[Object]) -> Result<OrderedSet<Value>> {
    values.iter().map(convert_value).collect()
}

fn convert_value(value: &Object) -> Result<Value> {
    let blank_node = || CoShaMoError::not_implemented("sh:in and sh:hasValue with blank nodes");
    match value {
        Object::Iri(iri) => Ok(Value::Iri(iri.clone())),
        Object::Literal(literal) => Ok(Value::Literal(Literal::from_concrete(literal, &PrefixMap::new())?)),
        Object::Triple {
            subject,
            predicate,
            object,
        } => match &**subject {
            IriOrBlankNode::Iri(subject) => Ok(Value::from(TripleValue {
                subject: subject.clone(),
                predicate: predicate.clone(),
                object: convert_value(object)?,
            })),
            IriOrBlankNode::BlankNode(_) => Err(blank_node()),
        },
        Object::BlankNode(_) => Err(blank_node()),
    }
}

/// Converts a model to a SHACL shapes graph. The property shapes and the nested shapes are blank
/// nodes.
///
/// It first checks that SHACL can represent the model, with [`CoShaMo::shacl_obstacles`].
pub fn coshamo2shacl(coshamo: &CoShaMo) -> Result<IRSchema> {
    let obstacles = coshamo.shacl_obstacles();
    if !obstacles.is_empty() {
        return Err(CoShaMoError::NotInShacl { obstacles });
    }
    let mut builder = ShapesBuilder {
        coshamo,
        shapes: HashMap::new(),
        shared: BTreeMap::new(),
        has_node_expressions: false,
        last_id: 0,
    };
    for (label, shape) in coshamo.shapes() {
        let constraint = ValueConstraint::from(shape.clone());
        builder.add_node_shape(label.into(), &constraint, shape)?;
    }
    let mut prefixmap = coshamo.prefixmap().clone().without_rich_qualifying();
    if builder.has_node_expressions() {
        for (alias, iri) in [
            ("shnex", ShaclNodeExprVocab::base_iri()),
            ("sparql", SparqlVocab::base_iri()),
        ] {
            if prefixmap.find(alias).is_none() {
                prefixmap.add_prefix(alias, iri.clone());
            }
        }
    }
    let ast = ASTSchema::new().with_prefixmap(prefixmap).with_shapes(builder.shapes);
    IRSchema::compile(&ast).map_err(|e| CoShaMoError::ShaclError { error: e.to_string() })
}

impl CoShaMo {
    /// The parts of the model that SHACL cannot represent, or that this crate cannot translate. If
    /// the result is empty, [`coshamo2shacl`] can convert the model.
    pub fn shacl_obstacles(&self) -> Vec<Obstacle> {
        let mut obstacles: Vec<_> = self.start_obstacle().into_iter().collect();
        let mut references: BTreeMap<&ShapeLabel, Vec<(ShapeLabel, bool)>> = BTreeMap::new();
        for (label, shape) in self.shapes() {
            let mut check = ShaclCheck::default();
            check.visit(&shape.clone().into(), false);
            let reasons = check.reasons.into_iter();
            obstacles.extend(reasons.map(|reason| Obstacle {
                shape: label.clone(),
                reason,
            }));
            references.insert(label, check.references);
            obstacles.extend(self.extends_obstacles(shape).map(|reason| Obstacle {
                shape: label.clone(),
                reason,
            }));
        }
        for (label, targets) in &references {
            let recursive = targets.iter().find(|(target, negated)| {
                let mut visited = BTreeSet::from([target]);
                let mut pending = vec![target];
                while let Some(next) = pending.pop() {
                    let targets = references.get(next).into_iter().flatten();
                    pending.extend(targets.map(|(target, _)| target).filter(|t| visited.insert(t)));
                }
                *negated && visited.contains(label)
            });
            if let Some((target, _)) = recursive {
                obstacles.push(Obstacle {
                    shape: (*label).clone(),
                    reason: format!(
                        "a recursive reference to {target} in a negation, in a node expression or in a sh:qualifiedValueShape with a maximum"
                    ),
                });
            }
        }
        obstacles
    }
}

impl CoShaMo {
    /// If the triples of the shape and of the ones that it extends have different predicates,
    /// `EXTENDS` is a conjunction, and SHACL can represent it with `sh:node`.
    fn extends_obstacles(&self, shape: &Shape) -> impl Iterator<Item = String> {
        let mut reasons = BTreeSet::new();
        let constraint = ValueConstraint::from(shape.clone());
        for host in nested_shapes(&constraint)
            .into_iter()
            .filter(|s| !s.extends().is_empty())
        {
            let mut paths = own_paths(host);
            if host.is_closed_for_some_triples() {
                reasons.insert("EXTENDS in a closed shape".to_owned());
            }
            for label in host.extends() {
                let mut inherited = BTreeSet::new();
                if let Some(obstacle) = self.add_inherited(label, &mut inherited, &mut BTreeSet::new()) {
                    reasons.insert(format!("EXTENDS @{label}, which is or extends {obstacle}"));
                }
                if paths
                    .iter()
                    .any(|path| inherited.iter().any(|other| path.overlaps(other)))
                {
                    reasons.insert(format!(
                        "EXTENDS @{label}, because several of its shapes have constraints on the same predicate"
                    ));
                }
                paths.extend(inherited);
            }
        }
        reasons.into_iter()
    }

    /// Adds the paths of a shape and of the ones that it extends. Returns what makes the conversion
    /// impossible, if anything.
    fn add_inherited(
        &self,
        label: &ShapeLabel,
        paths: &mut BTreeSet<Path>,
        visited: &mut BTreeSet<ShapeLabel>,
    ) -> Option<&'static str> {
        let shape = self.shape(label).filter(|_| visited.insert(label.clone()))?;
        if shape.is_closed_for_some_triples() {
            return Some("a closed shape");
        }
        // ShEx evaluates these shapes only with the triples of the extended shape
        if has_shapes(shape.constraint()) {
            return Some("a shape with other shapes about the same node");
        }
        paths.extend(own_paths(shape));
        shape
            .extends()
            .iter()
            .find_map(|label| self.add_inherited(label, paths, visited))
    }
}

fn own_paths(shape: &Shape) -> BTreeSet<Path> {
    let expressions = shape.expressions().iter().flat_map(TripleExpr::paths);
    shape.properties().keys().cloned().chain(expressions).collect()
}

/// The shapes about the same node.
fn nested_shapes(constraint: &ValueConstraint) -> Vec<&Shape> {
    match constraint {
        ValueConstraint::Shape(shape) => {
            let mut shapes = nested_shapes(shape.constraint());
            shapes.push(shape);
            shapes
        },
        ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => {
            constraints.iter().flat_map(nested_shapes).collect()
        },
        ValueConstraint::Not(constraint) => nested_shapes(constraint),
        _ => Vec::new(),
    }
}

fn has_shapes(constraint: &ValueConstraint) -> bool {
    match constraint {
        ValueConstraint::Ref(_) | ValueConstraint::Shape(_) => true,
        ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => constraints.iter().any(has_shapes),
        ValueConstraint::Not(constraint) => has_shapes(constraint),
        _ => false,
    }
}

/// Looks for what SHACL cannot represent in a shape.
#[derive(Default)]
struct ShaclCheck {
    reasons: BTreeSet<String>,
    /// The shapes that the shape refers to, and if a value that conforms to them can be an error.
    references: Vec<(ShapeLabel, bool)>,
}

impl ShaclCheck {
    fn visit_triples(&mut self, path: &Path, property: &Property) {
        let is_path = path.predicate().is_none() && !matches!(path, Path::NonAsserted(_));
        if is_path && !property.triple().is_any() {
            self.reasons.insert(format!(
                "a constraint on the triples of {path}, which is a property path"
            ));
        }
        if matches!(path, Path::NonAsserted(_)) && !property.set_constraints().is_empty() {
            self.reasons.insert(format!("a constraint on all the values of {path}"));
        }
    }

    /// The validators do not support recursion through a node expression, so it is like a negation.
    fn visit_property(&mut self, path: &Path, property: &Property, negated: bool) {
        let is_non_asserted = matches!(path, Path::NonAsserted(_));
        self.visit(property.value(), negated || is_non_asserted);
        let is_core = core_reifiers(path, property).is_some();
        self.visit(property.triple(), negated || !is_core);
    }

    fn visit(&mut self, constraint: &ValueConstraint, negated: bool) {
        match constraint {
            ValueConstraint::Facet(facet @ (Facet::TotalDigits(_) | Facet::FractionDigits(_))) => {
                self.reasons.insert(format!("the facet {facet}"));
            },
            ValueConstraint::TripleTerm(triple_term) => {
                triple_term.parts().into_iter().for_each(|part| self.visit(part, true));
            },
            ValueConstraint::Ref(label) => self.references.push((label.clone(), negated)),
            ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => {
                constraints.iter().for_each(|c| self.visit(c, negated));
            },
            ValueConstraint::Not(constraint) => self.visit(constraint, true),
            ValueConstraint::Shape(shape) => {
                self.visit(shape.constraint(), negated);
                self.references
                    .extend(shape.extends().iter().map(|label| (label.clone(), negated)));
                for (path, property) in shape.properties() {
                    self.visit_triples(path, property);
                    self.visit_property(path, property, negated);
                }
                for expression in shape.expressions() {
                    for (path, property) in expression.properties() {
                        self.visit_triples(path, property);
                    }
                    let mut properties = expression.properties().into_iter();
                    if properties.any(|(_, property)| !property.set_constraints().is_empty()) {
                        self.reasons
                            .insert("a constraint on all the values of a property in a triple expression".to_owned());
                    }
                    match translate(expression) {
                        Ok(alternatives) => {
                            for count in alternatives.iter().flatten() {
                                let (Count::All(path, property) | Count::Qualified(path, property)) = count;
                                let has_maximum =
                                    matches!(count, Count::Qualified(..)) && property.cardinality().max().is_some();
                                let in_expression =
                                    matches!(count, Count::Qualified(..)) && !property.triple().is_any();
                                self.visit_property(path, property, negated || has_maximum || in_expression);
                            }
                        },
                        Err(reason) => {
                            self.reasons.insert(reason);
                            for (path, property) in expression.properties() {
                                self.visit_property(path, property, negated);
                            }
                        },
                    }
                }
            },
            ValueConstraint::Any
            | ValueConstraint::Datatype(_)
            | ValueConstraint::NodeKind(_)
            | ValueConstraint::Class(_)
            | ValueConstraint::Values(_)
            | ValueConstraint::Stem(_)
            | ValueConstraint::Language(_)
            | ValueConstraint::Direction(_)
            | ValueConstraint::Facet(_) => {},
        }
    }
}

pub(crate) struct ShapesBuilder<'a> {
    coshamo: &'a CoShaMo,
    shapes: HashMap<Object, ASTShape>,
    /// The shapes that node expressions use.
    pub(crate) shared: BTreeMap<ValueConstraint, Object>,
    pub(crate) has_node_expressions: bool,
    last_id: usize,
}

impl ShapesBuilder<'_> {
    pub(crate) fn new_id(&mut self, kind: &str) -> Object {
        loop {
            self.last_id += 1;
            let id = format!("{kind}{}", self.last_id);
            if self.coshamo.shape(&ShapeLabel::BNode(id.clone())).is_none() {
                return Object::BlankNode(id);
            }
        }
    }

    /// `labelled` has the targets and the annotations.
    fn add_node_shape(&mut self, id: Object, constraint: &ValueConstraint, labelled: &Shape) -> Result<()> {
        // A node shape has the properties of one shape
        let host = constraint.conjuncts().into_iter().find_map(|conjunct| match conjunct {
            ValueConstraint::Shape(shape) => Some(&**shape),
            _ => None,
        });
        let mut components = self.convert_constraint(constraint, host)?;
        let mut parts = ShapeParts::default();
        if let Some(host) = host {
            for expression in &host.members() {
                if let TripleExpr::Property(path, property) = expression {
                    self.add_property(path, property, &mut parts)?;
                    continue;
                }
                let positions = expression.properties();
                let position = |count: &Count| positions.iter().position(|(path, _)| *path == count.path());
                let mut alternatives = translate(expression).map_err(CoShaMoError::not_implemented)?;
                for counts in &mut alternatives {
                    counts.sort_by_key(position);
                }
                alternatives.sort_by_cached_key(|counts| counts.iter().map(position).collect::<Vec<_>>());
                if let [counts] = alternatives.as_slice() {
                    self.add_counts(counts, expression, &mut parts)?;
                } else {
                    let shapes = alternatives.iter().map(|counts| {
                        let id = self.new_id("shape");
                        let mut parts = ShapeParts::default();
                        self.add_counts(counts, expression, &mut parts)?;
                        self.add_order(host, &parts.property_shapes);
                        let shape = ASTNodeShape::new(id.clone())
                            .with_property_shapes(parts.property_shapes)
                            .with_components(parts.components);
                        self.shapes.insert(id.clone(), ASTShape::node_shape(shape));
                        Ok(id)
                    });
                    components.push(ASTComponent::Or(shapes.collect::<Result<_>>()?));
                }
            }
            if host.closed() {
                // sh:closed only sees the sh:property of the same shape
                let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
                let all: BTreeSet<_> = host.expressions().iter().flat_map(TripleExpr::paths).collect();
                let paths = std::mem::take(&mut parts.paths);
                for path in all.difference(&paths).filter(|path| path.is_predicate()) {
                    self.add_property(path, &any, &mut parts)?;
                }
                components.push(ASTComponent::Closed {
                    is_closed: true,
                    by_types: false,
                    ignored_properties: HashSet::new(),
                });
            }
            for path in forbidden_paths(host) {
                let none = Cardinality::new(0, Some(0));
                parts
                    .components
                    .extend(self.count_triples(&path, &ValueConstraint::Any, none)?);
            }
            self.add_order(host, &parts.property_shapes);
        }
        components.extend(parts.components);
        if let Some(host) = host {
            // `shacl_obstacles` checks that the triples of both shapes are different
            components.extend(host.extends().iter().map(|label| ASTComponent::Node(label.into())));
        }
        let targets = labelled.target_classes().iter().cloned();
        let node_shape = ASTNodeShape::new(id.clone())
            .with_components(components)
            .with_targets(targets.map(|class| Target::Class(Object::Iri(class))).collect())
            .with_property_shapes(parts.property_shapes)
            .with_name(to_messages(labelled.annotations(), &RdfsVocab::rdfs_label()))
            .with_description(to_messages(labelled.annotations(), &RdfsVocab::rdfs_comment()));
        self.shapes.insert(id, ASTShape::node_shape(node_shape));
        Ok(())
    }

    /// The triples of a shapes graph have no order, so `sh:order` has the one of the shape.
    fn add_order(&mut self, host: &Shape, property_shapes: &[Object]) {
        if host.order().len() < 2 || property_shapes.len() < 2 {
            return;
        }
        for (order, id) in (0..).zip(property_shapes) {
            if let Some(ASTShape::PropertyShape(ps)) = self.shapes.get_mut(id) {
                **ps = (**ps).clone().with_order(Some(OrderValue::Integer(order)));
            }
        }
    }

    /// The id of a node shape with the constraint, for example to use it in a list of `sh:or`.
    pub(crate) fn shape_id(&mut self, constraint: &ValueConstraint) -> Result<Object> {
        if let ValueConstraint::Ref(label) = constraint {
            return Ok(label.into());
        }
        let id = self.new_id("shape");
        self.add_node_shape(id.clone(), constraint, &Shape::new())?;
        Ok(id)
    }

    /// The counts of an expression do not have its annotations.
    fn add_counts(&mut self, counts: &[Count], expression: &TripleExpr, parts: &mut ShapeParts) -> Result<()> {
        let properties = expression.properties();
        let annotate = |path: &Path, property: &Property| {
            let mut same_path = properties.iter().filter(|(p, _)| *p == path);
            let annotated = same_path.find(|(_, other)| !other.annotations().is_empty());
            let annotations = annotated.map(|(_, other)| other.annotations().clone());
            property.clone().with_annotations(annotations.unwrap_or_default())
        };
        for count in counts {
            match count {
                Count::All(path, property) => self.add_property(path, &annotate(path, property), parts)?,
                Count::Qualified(path, property)
                    if matches!(path, Path::NonAsserted(_)) || !property.triple().is_any() =>
                {
                    let constraint = property.triple_term(path);
                    let counts = self.count_triples(path, &constraint, property.cardinality())?;
                    parts.components.extend(counts);
                },
                Count::Qualified(path, property) => {
                    let id = self.add_qualified_shape(path, &annotate(path, property))?;
                    parts.add(path, id);
                },
            }
        }
        Ok(())
    }

    /// Adds a property shape, node expressions about the triples, or both.
    fn add_property(&mut self, path: &Path, property: &Property, parts: &mut ShapeParts) -> Result<()> {
        if let Path::NonAsserted(_) = path {
            let counts = self.count_triples(path, &ValueConstraint::Any, property.cardinality())?;
            parts.components.extend(counts);
            if property.cardinality().max() != Some(0) {
                let constraint = property.triple_term(path);
                parts.components.extend(self.match_triples(path, &constraint)?);
            }
            return Ok(());
        }
        let id = self.add_property_shape(path, property)?;
        parts.add(path, id);
        if core_reifiers(path, property).is_none() {
            parts.components.extend(self.match_triples(path, property.triple())?);
        }
        Ok(())
    }

    fn add_qualified_shape(&mut self, path: &Path, property: &Property) -> Result<Object> {
        // A node has each value once, so the maximum does not matter
        if let (ValueConstraint::Values(values), 1) = (property.value(), property.cardinality().min())
            && let (Some(value), 1) = (values.first(), values.len())
        {
            let component = ASTComponent::HasValue(to_value(value));
            return self.insert_property_shape(path, vec![component], None, property.annotations());
        }
        let (min, max) = to_counts(property.cardinality())?;
        let component = ASTComponent::QualifiedValueShape {
            shape: self.shape_id(property.value())?,
            q_min_count: min,
            q_max_count: max,
            disjoint: None,
            siblings: Vec::new(),
        };
        self.insert_property_shape(path, vec![component], None, property.annotations())
    }

    fn add_property_shape(&mut self, path: &Path, property: &Property) -> Result<Object> {
        let mut components = self.convert_property_values(property.value())?;
        let (min, max) = to_counts(property.cardinality())?;
        components.extend(min.map(ASTComponent::MinCount));
        components.extend(max.map(ASTComponent::MaxCount));
        let set_constraints = property.set_constraints().iter().map(to_set_component);
        components.extend(set_constraints.collect::<Result<Vec<_>>>()?);
        let blocks = core_reifiers(path, property).unwrap_or_default();
        let reifiers = self.add_reifier_info(&blocks)?;
        self.insert_property_shape(path, components, reifiers, property.annotations())
    }

    fn insert_property_shape(
        &mut self,
        path: &Path,
        components: Vec<ASTComponent>,
        reifiers: Option<ReifierInfo>,
        annotations: &Annotations,
    ) -> Result<Object> {
        let id = self.new_id("property");
        let property_shape = ASTPropertyShape::new(id.clone(), to_shacl_path(path)?)
            .with_components(components)
            .with_reifier_shape(reifiers)
            .with_name(to_messages(annotations, &RdfsVocab::rdfs_label()))
            .with_description(to_messages(annotations, &RdfsVocab::rdfs_comment()));
        self.shapes.insert(id.clone(), ASTShape::property_shape(property_shape));
        Ok(id)
    }

    /// The components of a property shape for a constraint on its values.
    fn convert_property_values(&mut self, constraint: &ValueConstraint) -> Result<Vec<ASTComponent>> {
        let conjuncts = constraint.conjuncts().into_iter();
        let (expressions, others): (Vec<_>, Vec<_>) = conjuncts.partition(|c| needs_node_shape(c));
        let all = |constraints: Vec<&ValueConstraint>| ValueConstraint::and(constraints.into_iter().cloned());
        let mut components = self.convert_constraint(&all(others), None)?;
        if !expressions.is_empty() {
            components.push(ASTComponent::Node(self.shape_id(&all(expressions))?));
        }
        Ok(components)
    }

    /// The components that represent a constraint, except the ones of the shape in `host`.
    fn convert_constraint(&mut self, constraint: &ValueConstraint, host: Option<&Shape>) -> Result<Vec<ASTComponent>> {
        let mut components = Vec::new();
        for conjunct in constraint.conjuncts() {
            let simple = if needs_node_shape(conjunct) {
                Some(self.add_node_expressions(conjunct)?)
            } else {
                to_simple_components(conjunct)?
            };
            if let Some(simple) = simple {
                // A shape has at most one sh:datatype, sh:nodeKind, sh:in and facet of each kind
                let is_repeated = |new: &ASTComponent| {
                    let is_single = !matches!(new, ASTComponent::Expression { .. } | ASTComponent::BasicSparql { .. });
                    is_single && components.iter().any(|c| discriminant(c) == discriminant(new))
                };
                if simple.iter().any(is_repeated) {
                    components.push(ASTComponent::Node(self.shape_id(conjunct)?));
                } else {
                    components.extend(simple);
                }
                continue;
            }
            components.push(match conjunct {
                ValueConstraint::Class(class) => ASTComponent::Class(vec![Object::Iri(class.clone())]),
                ValueConstraint::Or(constraints) => {
                    ASTComponent::Or(constraints.iter().map(|c| self.shape_id(c)).collect::<Result<_>>()?)
                },
                ValueConstraint::Not(constraint) => ASTComponent::Not(self.shape_id(constraint)?),
                ValueConstraint::Shape(shape) if host == Some(&**shape) => continue,
                // Not sh:property, because its results have the value as the focus node
                ValueConstraint::Ref(_) | ValueConstraint::Shape(_) => ASTComponent::Node(self.shape_id(conjunct)?),
                _ => continue,
            });
        }
        Ok(components)
    }
}

/// What a node shape has for the triples of a node.
#[derive(Default)]
struct ShapeParts {
    property_shapes: Vec<Object>,
    /// The paths of the property shapes.
    paths: BTreeSet<Path>,
    /// The node expressions.
    components: Vec<ASTComponent>,
}

impl ShapeParts {
    fn add(&mut self, path: &Path, id: Object) {
        self.property_shapes.push(id);
        self.paths.insert(path.clone());
    }
}

/// The components of a constraint without other shapes.
fn to_simple_components(constraint: &ValueConstraint) -> Result<Option<Vec<ASTComponent>>> {
    let language = |constraint: &ValueConstraint| match constraint {
        ValueConstraint::Stem(Stem::Language(lang)) => Some(lang.clone()),
        _ => None,
    };
    Ok(Some(match constraint {
        ValueConstraint::Datatype(iri) => vec![ASTComponent::Datatype(vec![IriRef::iri(iri.clone())])],
        ValueConstraint::NodeKind(node_kind) => vec![ASTComponent::NodeKind(vec![(*node_kind).into()])],
        ValueConstraint::Values(values) => {
            vec![ASTComponent::In(values.iter().map(to_value).collect())]
        },
        ValueConstraint::Facet(facet) => vec![to_component(facet)?],
        ValueConstraint::Stem(Stem::Language(lang)) => vec![ASTComponent::LanguageIn(vec![lang.clone().into()])],
        ValueConstraint::Stem(stem) => {
            let pattern = stem.pattern()?.map(|pattern| to_component(&Facet::Pattern(pattern)));
            let node_kind = ASTComponent::NodeKind(vec![stem.node_kind().into()]);
            [Ok(node_kind)].into_iter().chain(pattern).collect::<Result<_>>()?
        },
        ValueConstraint::Or(constraints) => match constraints.iter().map(language).collect::<Option<Vec<_>>>() {
            Some(langs) => vec![ASTComponent::LanguageIn(langs.into_iter().map(Into::into).collect())],
            None => return Ok(None),
        },
        _ => return Ok(None),
    }))
}

fn to_value(value: &Value) -> shacl::types::Value {
    match value {
        Value::Iri(iri) => shacl::types::Value::Iri(IriRef::iri(iri.clone())),
        Value::Literal(literal) => shacl::types::Value::Literal(literal.to_concrete()),
        Value::TripleTerm(_) => shacl::types::Value::TripleTerm(to_object(value)),
    }
}

fn to_object(value: &Value) -> Object {
    match value {
        Value::Iri(iri) => Object::Iri(iri.clone()),
        Value::Literal(literal) => Object::Literal(literal.to_concrete()),
        Value::TripleTerm(triple) => Object::Triple {
            subject: Box::new(IriOrBlankNode::Iri(triple.subject.clone())),
            predicate: triple.predicate.clone(),
            object: Box::new(to_object(&triple.object)),
        },
    }
}

fn to_shacl_path(path: &Path) -> Result<SHACLPath> {
    let all = |paths: Vec<&Path>| paths.into_iter().map(to_shacl_path).collect::<Result<Vec<_>>>();
    Ok(match path {
        Path::Predicate(predicate) => SHACLPath::iri(predicate.clone()),
        Path::Inverse(predicate) => SHACLPath::inverse(SHACLPath::iri(predicate.clone())),
        Path::Sequence(paths) => SHACLPath::Sequence {
            paths: all(paths.iter().collect())?,
        },
        Path::Alternative(paths) => SHACLPath::Alternative {
            paths: all(paths.iter().collect())?,
        },
        Path::ZeroOrMore(path) => SHACLPath::ZeroOrMore {
            path: Box::new(to_shacl_path(path)?),
        },
        Path::OneOrMore(path) => SHACLPath::OneOrMore {
            path: Box::new(to_shacl_path(path)?),
        },
        Path::ZeroOrOne(path) => SHACLPath::ZeroOrOne {
            path: Box::new(to_shacl_path(path)?),
        },
        Path::NonAsserted(_) => return Err(CoShaMoError::not_implemented(format!("the SHACL path of {path}"))),
    })
}

/// The minimum and the maximum, if they are necessary.
fn to_counts(cardinality: Cardinality) -> Result<(Option<isize>, Option<isize>)> {
    let count = |n: u32| {
        isize::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
            cardinality: cardinality.to_string(),
        })
    };
    let min = Some(cardinality.min()).filter(|min| *min > 0);
    Ok((min.map(count).transpose()?, cardinality.max().map(count).transpose()?))
}

fn to_component(facet: &Facet) -> Result<ASTComponent> {
    let length =
        |n: u32| isize::try_from(n).map_err(|_| CoShaMoError::not_implemented(format!("the SHACL length {n}")));
    // The validator only compares literals in the form that the Turtle parser gives them
    let literal = |bound: &Bound| bound.literal().to_concrete();
    Ok(match facet {
        Facet::MinLength(n) => ASTComponent::MinLength(length(*n)?),
        Facet::MaxLength(n) => ASTComponent::MaxLength(length(*n)?),
        Facet::Pattern(pattern) => ASTComponent::Pattern {
            pattern: pattern.regex().to_owned(),
            flags: pattern.flags().map(str::to_owned),
        },
        Facet::MinInclusive(bound) => ASTComponent::MinInclusive(literal(bound)),
        Facet::MinExclusive(bound) => ASTComponent::MinExclusive(literal(bound)),
        Facet::MaxInclusive(bound) => ASTComponent::MaxInclusive(literal(bound)),
        Facet::MaxExclusive(bound) => ASTComponent::MaxExclusive(literal(bound)),
        Facet::TotalDigits(_) | Facet::FractionDigits(_) => {
            return Err(CoShaMoError::not_implemented(format!("{facet} in SHACL")));
        },
    })
}

fn count(n: usize) -> Result<u32> {
    u32::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
        cardinality: n.to_string(),
    })
}

fn qualified_count(n: isize) -> Result<u32> {
    u32::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
        cardinality: n.to_string(),
    })
}

fn convert_label(id: &Object) -> Result<ShapeLabel> {
    match id {
        Object::Iri(iri) => Ok(ShapeLabel::Iri(iri.clone())),
        Object::BlankNode(id) => Ok(ShapeLabel::BNode(id.clone())),
        other => Err(CoShaMoError::ShaclError {
            error: format!("{other} cannot be a shape"),
        }),
    }
}

/// The parameter of a component, for example `sh:pattern`.
fn component_name(component: &IRComponent) -> String {
    if let IRComponent::BasicSparql(_) = component {
        return "sh:sparql".to_owned();
    }
    if let IRComponent::Custom(constraint) = component {
        return constraint.component.iri.to_string();
    }
    // For example, http://www.w3.org/ns/shacl#PatternConstraintComponent
    let iri = IriS::from(component);
    let local = iri.as_str().rsplit('#').next().unwrap_or_default();
    let mut name = local.trim_end_matches("ConstraintComponent").chars();
    let first = name.next().map(|c| c.to_ascii_lowercase());
    format!("sh:{}{}", first.unwrap_or_default(), name.as_str())
}

impl From<&ShapeLabel> for Object {
    fn from(label: &ShapeLabel) -> Self {
        match label {
            ShapeLabel::Iri(iri) => Object::Iri(iri.clone()),
            ShapeLabel::BNode(id) => Object::BlankNode(id.clone()),
        }
    }
}

fn convert_node_kind(node_kind: &shacl::types::NodeKind) -> Result<NodeKind> {
    Ok(match node_kind {
        shacl::types::NodeKind::Iri => NodeKind::Iri,
        shacl::types::NodeKind::BNode => NodeKind::BNode,
        shacl::types::NodeKind::Lit => NodeKind::Literal,
        shacl::types::NodeKind::BNodeOrIri => NodeKind::NonLiteral,
        shacl::types::NodeKind::BNodeOrLit => NodeKind::BNodeOrLiteral,
        shacl::types::NodeKind::IriOrLit => NodeKind::IriOrLiteral,
        shacl::types::NodeKind::TripleTerm => NodeKind::TripleTerm,
    })
}

impl From<NodeKind> for shacl::types::NodeKind {
    fn from(node_kind: NodeKind) -> Self {
        match node_kind {
            NodeKind::Iri => shacl::types::NodeKind::Iri,
            NodeKind::BNode => shacl::types::NodeKind::BNode,
            NodeKind::Literal => shacl::types::NodeKind::Lit,
            NodeKind::NonLiteral => shacl::types::NodeKind::BNodeOrIri,
            NodeKind::BNodeOrLiteral => shacl::types::NodeKind::BNodeOrLit,
            NodeKind::IriOrLiteral => shacl::types::NodeKind::IriOrLit,
            NodeKind::TripleTerm => shacl::types::NodeKind::TripleTerm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;

    const PREFIXES: &str = "PREFIX : <http://example.org/>\n\
        PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>\n\
        PREFIX sh: <http://www.w3.org/ns/shacl#>\n\
        PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n";

    fn convert(options: ConversionOptions, shapes: &str) -> Result<CoShaMo> {
        let schema = IRSchema::from_str(
            &format!("{PREFIXES}{shapes}"),
            &RDFFormat::Turtle,
            None,
            &ReaderMode::Strict,
        )
        .unwrap_or_else(|e| panic!("{shapes}: {e}"));
        Shacl2CoShaMo::new(options).convert(&schema)
    }

    /// Each shapes graph has one feature that the model cannot represent.
    const SKIPPABLE: [(&str, &str); 9] = [
        (
            ":S a sh:NodeShape ; sh:targetNode :n ; sh:property [ sh:path :p ] .",
            "targets that are not classes",
        ),
        (
            ":S a sh:NodeShape ; sh:equals :q ; sh:property [ sh:path :p ] .",
            "sh:equals in a node shape",
        ),
        (
            ":S a sh:NodeShape ; sh:severity sh:Warning ; sh:property [ sh:path :p ] .",
            "sh:severity",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:message \"m\" ] .",
            "sh:message",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ] ; sh:node [ sh:name \"n\" ] .",
            "sh:name",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ] ; sh:node [ sh:description \"d\" ] .",
            "sh:description",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:group :g ] .",
            "sh:group",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:nodeKind sh:IRI ; sh:equals ( :q :r ) ] .",
            "sh:equals in a property shape",
        ),
        (
            ":S a sh:NodeShape ; sh:closed sh:ByTypes ; sh:property [ sh:path :p ] .",
            "sh:closed sh:ByTypes",
        ),
    ];

    /// These features hide a property or a value constraint.
    const NOT_SKIPPABLE: [(&str, &str); 7] = [
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:node :P ] . :P sh:path :q ; sh:node :P .",
            "recursive SHACL property shapes",
        ),
        (
            ":S a sh:NodeShape ; sh:or ( [ sh:path :p ; sh:expression [ shnex:pathValues :off ] ] [ sh:path :q ] ) .",
            "sh:expression in a property shape",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:deactivated [ shnex:pathValues :off ] ] .",
            "sh:deactivated",
        ),
        (
            ":S a sh:NodeShape ; sh:nodeKind sh:IRI {| sh:deactivated true |} .",
            "sh:deactivated in a constraint",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:nodeKind sh:IRI {| sh:deactivated true |} ] .",
            "sh:deactivated in a constraint",
        ),
        (
            ":S a sh:NodeShape ; sh:nodeKind sh:IRI ; sh:condition [ sh:class :C ] .",
            "sh:condition",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:condition [ sh:class :C ] ] .",
            "sh:condition",
        ),
    ];

    #[test]
    fn values_can_be_from_rdf_1_2() {
        let values = "\"a\"@en--ltr <<( :a :p <<( :b :q 1 )>> )>>";
        let shapes = format!(":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:in ( {values} ) ] .");
        let coshamo = convert(ConversionOptions::new(), &shapes).unwrap();
        let yaml = coshamo.to_yaml();
        assert!(
            yaml.contains("'\"a\"@en--ltr', '<<( :a :p <<( :b :q 1 )>> )>>'"),
            "{yaml}"
        );
        let schema = coshamo2shacl(&coshamo).unwrap();
        let converted = Shacl2CoShaMo::default().convert(&schema).unwrap();
        assert_eq!(converted.shapes(), coshamo.shapes());
    }

    #[test]
    fn unsupported_features_are_errors() {
        for (shapes, feature) in SKIPPABLE.into_iter().chain(NOT_SKIPPABLE) {
            let error = convert(ConversionOptions::new(), shapes)
                .expect_err(&format!("{shapes} should be an error"))
                .to_string();
            assert!(error.contains(feature), "{shapes}: {error}");
        }
    }

    #[test]
    fn lossy_conversion_skips_only_some_features() {
        let options = ConversionOptions::new().with_lossy(true);
        for (shapes, _) in SKIPPABLE {
            let coshamo = convert(options, shapes).unwrap_or_else(|e| panic!("{shapes}: {e}"));
            assert_eq!(coshamo.shapes()[0].properties().len(), 1, "{shapes}");
        }
        for (shapes, _) in NOT_SKIPPABLE {
            assert!(convert(options, shapes).is_err(), "{shapes} should be an error");
        }
    }

    #[test]
    fn conformance_only_skips_what_does_not_change_the_conformance() {
        let options = ConversionOptions::new().with_conformance_only(true);
        for (shapes, feature) in SKIPPABLE {
            let skipped = matches!(
                feature,
                "targets that are not classes"
                    | "sh:severity"
                    | "sh:message"
                    | "sh:name"
                    | "sh:description"
                    | "sh:group"
            );
            assert_eq!(convert(options, shapes).is_ok(), skipped, "{shapes}");
        }
    }

    /// Converts the shapes to YAML and to SHACL, and checks that the model does not change.
    fn assert_yaml(shapes: &str, expected: &str) {
        let coshamo = convert(ConversionOptions::new(), shapes).unwrap_or_else(|e| panic!("{shapes}: {e}"));
        // The prefix is empty, and YAML quotes `:p`
        let text = coshamo.to_yaml().replace('"', "");
        assert!(text.contains(expected), "{shapes}: no '{expected}' in\n{text}");
        let yaml = coshamo.to_yaml();
        assert_eq!(CoShaMo::from_yaml(&yaml).unwrap().shapes(), coshamo.shapes(), "{yaml}");
        let again = coshamo2shacl(&coshamo).unwrap_or_else(|e| panic!("{shapes}: {e}"));
        let again = Shacl2CoShaMo::default().convert(&again).unwrap();
        assert_eq!(again.shapes(), coshamo.shapes(), "{shapes}: {}", again.to_yaml());
    }

    #[test]
    fn property_paths() {
        for (path, expected) in [
            ("( :p :q )", ":p/:q"),
            ("[ sh:alternativePath ( :q :p ) ]", ":q|:p"),
            ("[ sh:zeroOrMorePath :p ]", ":p*"),
            ("[ sh:oneOrMorePath :p ]", ":p+"),
            ("[ sh:zeroOrOnePath :p ]", ":p?"),
            ("[ sh:inversePath ( :p :q ) ]", "^:q/^:p"),
            (
                "( [ sh:alternativePath ( :p [ sh:inversePath :q ] ) ] [ sh:zeroOrMorePath ( :r <http://other.org/s> ) ] )",
                "(:p|^:q)/(:r/<http://other.org/s>)*",
            ),
        ] {
            let shapes = format!(":S a sh:NodeShape ; sh:property [ sh:path {path} ; sh:nodeKind sh:IRI ] .");
            assert_yaml(&shapes, expected);
        }
        // The paths have no order inside an alternative
        let shapes = ":S a sh:NodeShape ; sh:property [ sh:path [ sh:alternativePath ( :p :q ) ] ; sh:maxCount 1 ] ,
            [ sh:path [ sh:alternativePath ( :q :p ) ] ; sh:minCount 1 ] .";
        assert_yaml(shapes, ":q|:p: {}");
        assert_yaml(
            ":S a sh:NodeShape ; sh:property [ sh:path ( :p :q ) ; sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ;
                sh:qualifiedMinCount 1 ] .",
            "- { eachOf: [",
        );
    }

    #[test]
    fn constraints_on_sets_of_values() {
        for (constraint, expected) in [
            ("sh:uniqueLang true", "uniqueLang: true"),
            ("sh:equals :q", "equals: :q"),
            ("sh:equals :q , :r", "equals: [:q, :r]"),
            ("sh:disjoint :q", "disjoint: :q"),
            ("sh:lessThan :q", "lessThan: :q"),
            ("sh:lessThanOrEquals :q", "lessThanOrEquals: :q"),
            ("sh:subsetOf :q", "subsetOf: :q"),
            (
                "sh:uniqueLang true ; sh:disjoint :q ; sh:datatype rdf:langString",
                "uniqueLang: true, disjoint: :q",
            ),
        ] {
            let shapes = format!(
                "PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>\n:S a sh:NodeShape ; sh:property [ sh:path :p ; {constraint} ] ."
            );
            assert_yaml(&shapes, expected);
        }
        assert_yaml(
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:uniqueLang false ] .",
            ":p: { card: 0..* }",
        );
        assert_yaml(
            ":S a sh:NodeShape ; sh:not [ sh:property [ sh:path :p ; sh:equals :q ] ] .",
            "not: { shape: { properties: { :p: { card: 0..*, equals: :q } } } }",
        );
    }

    #[test]
    fn the_constraints_on_all_the_values_stay_with_counts() {
        for counts in [
            "sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; sh:qualifiedMinCount 1",
            "sh:hasValue :v",
            // As :p IRI ; :p LITERAL in ShEx
            "sh:minCount 2 ; sh:maxCount 2 ; sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ;
                sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1 ] , [ sh:path :p ;
                sh:qualifiedValueShape [ sh:nodeKind sh:Literal ] ; sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1",
        ] {
            let shapes = format!(":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:disjoint :q ; {counts} ] .");
            assert_yaml(&shapes, "disjoint: :q");
        }
    }

    #[test]
    fn a_closed_shape_does_not_allow_the_predicates_of_a_property_path() {
        assert_yaml(
            ":S a sh:NodeShape ; sh:closed true ; sh:property [ sh:path ( :p :q ) ; sh:deactivated true ] , [ sh:path :r ] .",
            "closed: true\n    properties:\n      :r: { card: 0..* }\n",
        );
    }

    #[test]
    fn deactivated_shapes_accept_every_node() {
        let empty = convert(ConversionOptions::new(), ":S a sh:NodeShape .").unwrap();
        for shapes in [
            // Not converted, because no node is validated with them
            ":S a sh:NodeShape ; sh:deactivated true ; sh:equals :q ; sh:targetClass :C .",
            ":S a sh:NodeShape ; sh:property [ sh:path ( :p :q ) ; sh:minCount 1 ; sh:deactivated true ] .",
            ":S a sh:NodeShape ; sh:node [ sh:nodeKind sh:IRI ; sh:deactivated true ] .",
            ":S a sh:PropertyShape ; sh:path :p ; sh:minCount 1 ; sh:deactivated true .",
        ] {
            let coshamo = convert(ConversionOptions::new(), shapes).unwrap_or_else(|e| panic!("{shapes}: {e}"));
            assert_eq!(coshamo.shapes(), empty.shapes(), "{shapes}");
        }
        for (shapes, expected) in [
            (
                ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:minCount 1 ; sh:deactivated false ] .",
                ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:minCount 1 ] .",
            ),
            // It is not "true"
            (
                ":S a sh:NodeShape ; sh:nodeKind sh:IRI ; sh:deactivated \"1\"^^xsd:boolean .",
                ":S a sh:NodeShape ; sh:nodeKind sh:IRI .",
            ),
            // sh:closed allows the predicate
            (
                ":S a sh:NodeShape ; sh:closed true ; sh:property [ sh:path :p ; sh:maxCount 0 ; sh:deactivated true ] .",
                ":S a sh:NodeShape ; sh:closed true ; sh:property [ sh:path :p ] .",
            ),
            (
                ":S a sh:NodeShape ; sh:not [ sh:nodeKind sh:IRI ; sh:deactivated true ] .",
                ":S a sh:NodeShape ; sh:in () .",
            ),
        ] {
            let shapes = convert(ConversionOptions::new(), shapes).unwrap_or_else(|e| panic!("{shapes}: {e}"));
            let expected = convert(ConversionOptions::new(), expected).unwrap();
            assert_eq!(shapes.shapes(), expected.shapes());
        }
    }

    #[test]
    fn property_shapes_outside_a_node_shape() {
        let options = ConversionOptions::new().with_conformance_only(true);
        let shapes = |shapes: &str| convert(options, shapes).unwrap_or_else(|e| panic!("{shapes}: {e}"));
        let expected = shapes(":P a sh:NodeShape ; sh:property [ sh:path :p ; sh:minCount 1 ] .");
        assert_eq!(
            shapes(":P sh:path :p ; sh:minCount 1 ; sh:targetNode :n .").shapes(),
            expected.shapes()
        );

        // A property shape with targets is also a shape if a node shape has it
        let both = shapes(":P sh:path :p ; sh:minCount 1 ; sh:targetNode :n . :S a sh:NodeShape ; sh:property :P .");
        let [p, s] = [0, 1].map(|i| &both.shapes()[i]);
        assert_eq!(p, &expected.shapes()[0]);
        assert_eq!(p.properties(), s.properties());

        let class = shapes(":P sh:path :p ; sh:targetClass :C .");
        assert_eq!(class.shapes()[0].target_classes().len(), 1);
    }

    #[test]
    fn language_ranges() {
        let shape = |langs: &str| format!(":S a sh:NodeShape ; sh:languageIn ( {langs} ) .");
        assert_converts_to(
            &shape("\"en\" \"*\""),
            "or: [{ languageStem: en }, { datatype: <http://www.w3.org/1999/02/22-rdf-syntax-ns#langString> }]",
        );
        let error = convert(ConversionOptions::new(), &shape("\"en_US\""))
            .unwrap_err()
            .to_string();
        assert!(error.contains("en_US"), "{error}");
    }

    #[test]
    fn required_values() {
        assert_converts_to(":S a sh:NodeShape ; sh:hasValue :a .", "values: [ex:a]");
        let property = |components: &str| format!(":S a sh:NodeShape ; sh:property [ sh:path :p ; {components} ] .");
        let expected = |value: &str| {
            format!(
                "{{ eachOf: [{{ ex:p: {{ values: [{value}] }} }}, {{ ex:p: {{ not: {{ values: [{value}] }}, card: 0..* }} }}] }}"
            )
        };
        assert_converts_to(&property("sh:hasValue 1"), &format!("expressions: [{}]", expected("1")));
        assert_converts_to(
            &property("sh:hasValue 1 , :a ; sh:maxCount 2"),
            &format!(
                "properties: {{ ex:p: {{ card: 0..2 }} }}, expressions: [{}, {}]",
                expected("1"),
                expected("ex:a")
            ),
        );
        // There is no place for other values
        assert_converts_to(
            &property("sh:hasValue 1 ; sh:nodeKind sh:Literal ; sh:maxCount 1"),
            "properties: { ex:p: { values: [1], nodeKind: Literal } }",
        );
        assert_converts_to(
            &property("sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; sh:qualifiedMinCount 2 ; sh:maxCount 2"),
            "properties: { ex:p: { nodeKind: IRI, card: 2 } }",
        );
    }

    fn assert_converts_to(shapes: &str, shape: &str) {
        let coshamo = convert(ConversionOptions::new(), shapes).unwrap();
        let expected = CoShaMo::from_yaml(&format!(
            "prefixes: {{ ex: http://example.org/, xsd: http://www.w3.org/2001/XMLSchema# }}\n\
             shapes: {{ ex:S: {{ {shape} }} }}"
        ))
        .unwrap();
        assert_eq!(coshamo.shapes(), expected.shapes(), "{}", coshamo.to_yaml());
    }

    #[test]
    fn property_shapes_with_the_same_path_are_one_property() {
        assert_converts_to(
            ":S a sh:NodeShape ;
               sh:property [ sh:path :p ; sh:datatype xsd:string ; sh:minCount 1 ] ;
               sh:property [ sh:path :p ; sh:nodeKind sh:Literal ; sh:minCount 2 ; sh:maxCount 5 ] .",
            "properties: { ex:p: { datatype: xsd:string, nodeKind: Literal, card: 2..5 } }",
        );
    }

    #[test]
    fn ignored_properties_of_a_closed_shape_are_properties() {
        assert_converts_to(
            ":S a sh:NodeShape ; sh:closed true ; sh:ignoredProperties ( :p :q ) ; sh:property [ sh:path :p ; sh:minCount 1 ] .",
            "closed: true, properties: { ex:p: { card: 1..* }, ex:q: { card: 0..* } }",
        );
        assert_converts_to(
            ":S a sh:NodeShape ; sh:closed false ; sh:ignoredProperties ( :q ) .",
            "",
        );
    }

    #[test]
    fn target_classes_are_kept() {
        assert_converts_to(
            ":S a sh:NodeShape ; sh:targetClass :C , :D .",
            "targetClass: [ex:C, ex:D]",
        );
        assert_converts_to(
            ":S a sh:NodeShape , <http://www.w3.org/2000/01/rdf-schema#Class> .",
            "targetClass: ex:S",
        );
        let coshamo =
            CoShaMo::from_yaml("shapes: { _:s: { targetClass: [<http://e.org/C>, <http://e.org/D>] } }").unwrap();
        let again = Shacl2CoShaMo::default()
            .convert(&coshamo2shacl(&coshamo).unwrap())
            .unwrap();
        assert_eq!(again.shapes(), coshamo.shapes());
    }

    #[test]
    fn repeated_constraints_are_kept() {
        for shape in [
            "properties: { <http://e.org/p>: { datatype: [<http://e.org/d1>, <http://e.org/d2>] } }",
            "nodeKind: [IRI, NonLiteral]",
            "closed: true, shape: { properties: { <http://e.org/p>: {} } }",
            "pattern: [a, b, { regex: a, flags: i }], length: 3, minInclusive: [1, '\"2020-01-01\"^^<http://e.org/date>']",
            "or: [{ nodeKind: IRI }, { nodeKind: BNode }], and: [{ or: [{ shape: _:s }, { nodeKind: BNode }] }]",
        ] {
            let coshamo = CoShaMo::from_yaml(&format!("shapes: {{ _:s: {{ {shape} }} }}")).unwrap();
            let schema = coshamo2shacl(&coshamo).unwrap();
            let again = Shacl2CoShaMo::default().convert(&schema).unwrap();
            assert_eq!(again.shapes(), coshamo.shapes(), "{shape}: {}", again.to_yaml());
        }
    }

    #[test]
    fn facets_have_a_simplest_form() {
        assert_converts_to(
            ":S a sh:NodeShape ; sh:pattern \"a\\\\/b\" ; sh:flags \"mi\" ; sh:minLength 2 ; sh:maxLength 2 .",
            "length: 2, pattern: { regex: a/b, flags: im }",
        );
        assert_converts_to(
            ":S a sh:NodeShape ; sh:pattern \"a.b\" ; sh:flags \"q\" ; sh:maxExclusive \"5\"^^xsd:byte ; sh:minExclusive 1.50 .",
            "pattern: 'a\\.b', maxExclusive: 5, minExclusive: 1.5",
        );
        assert_converts_to(
            ":S a sh:NodeShape ; sh:minInclusive \"2020-01-01\"^^xsd:date .",
            "minInclusive: '\"2020-01-01\"^^xsd:date'",
        );
    }

    #[test]
    fn digits_are_not_in_shacl() {
        for facet in ["totalDigits", "fractionDigits"] {
            let coshamo = CoShaMo::from_yaml(&format!("shapes: {{ _:s: {{ {facet}: 2 }} }}")).unwrap();
            let error = coshamo2shacl(&coshamo).unwrap_err().to_string();
            assert!(error.contains(&facet.to_uppercase()), "{error}");
        }
    }

    #[test]
    fn all_the_obstacles_are_reported_before_the_conversion() {
        let coshamo = CoShaMo::from_yaml(
            "prefixes: { ex: http://example.org/ }
shapes:
  ex:Digits: { totalDigits: 2, not: { fractionDigits: 1 } }
  ex:Group: { expressions: [{ ex:p: {}, ex:q: {}, card: 0..* }], properties: { ex:r: {} } }
  ex:Not: { not: { shape: ex:Not2 } }
  ex:Not2: { properties: { ex:p: { shape: ex:Not } } }
  ex:Maximum: { expressions: [{ eachOf: [{ ex:p: { shape: ex:Maximum } }, { ex:p: { nodeKind: Literal, card: 0..1 } }] }] }
  ex:Recursive: { expressions: [{ oneOf: [{ ex:p: { shape: ex:Recursive } }, { ex:q: {} }] }] }
  ex:Other: { not: { shape: ex:Recursive } }",
        )
        .unwrap();
        let obstacles = coshamo.shacl_obstacles();
        let found: Vec<_> = obstacles.iter().map(ToString::to_string).collect();
        assert_eq!(found.len(), 5, "{found:#?}");
        for (obstacle, parts) in found.iter().zip([
            ["Digits", "FRACTIONDIGITS 1"],
            ["Digits", "TOTALDIGITS 2"],
            ["Group", "depend on each other"],
            ["Maximum", "a recursive reference"],
            ["Not", "a recursive reference"],
        ]) {
            assert!(parts.iter().all(|part| obstacle.contains(part)), "{obstacle}");
        }
        let error = coshamo2shacl(&coshamo).unwrap_err().to_string();
        assert!(found.iter().all(|obstacle| error.contains(obstacle)), "{error}");
    }

    #[test]
    fn qualified_value_shapes_are_triple_expressions() {
        for (counts, expression) in [
            ("sh:qualifiedMinCount 0", None),
            (
                "sh:qualifiedMinCount 1",
                Some("{ eachOf: [{ ex:p: { nodeKind: IRI, card: 1..* } }, { ex:p: { card: 0..* } }] }"),
            ),
            (
                "sh:qualifiedMaxCount 1",
                Some(
                    "{ eachOf: [{ ex:p: { nodeKind: IRI, card: 0..1 } }, { ex:p: { not: { nodeKind: IRI }, card: 0..* } }] }",
                ),
            ),
        ] {
            assert_converts_to(
                &format!(
                    ":S a sh:NodeShape ; sh:property
                     [ sh:path :p ; sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; {counts} ] ."
                ),
                &match expression {
                    Some(expression) => format!("expressions: [{expression}]"),
                    None => "properties: { ex:p: { card: 0..* } }".to_owned(),
                },
            );
        }
    }

    #[test]
    fn exactly_one_shape() {
        assert_converts_to(
            ":S a sh:NodeShape ; sh:xone ( [ sh:nodeKind sh:IRI ] [ sh:class :C ] [ sh:path :p ; sh:minCount 1 ] ) .",
            "or: [
               { nodeKind: IRI, not: [{ class: ex:C }, { shape: { properties: { ex:p: { card: 1..* } } } }] },
               { class: ex:C, not: [{ nodeKind: IRI }, { shape: { properties: { ex:p: { card: 1..* } } } }] },
               { shape: { properties: { ex:p: { card: 1..* } } }, not: [{ nodeKind: IRI }, { class: ex:C }] }
             ]",
        );
        assert_converts_to(
            ":S a sh:NodeShape ; sh:xone ( [ sh:nodeKind sh:IRI ] ) .",
            "nodeKind: IRI",
        );
    }

    #[test]
    fn property_shapes_can_be_operands_and_have_properties() {
        assert_converts_to(
            ":S a sh:NodeShape ; sh:not [ sh:path :p ; sh:minCount 1 ] ; sh:node :P . :P sh:path :q ; sh:maxCount 1 .",
            "not: { shape: { properties: { ex:p: { card: 1..* } } } }, properties: { ex:q: { card: 0..1 } }",
        );
        assert_converts_to(
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:closed true ; sh:ignoredProperties ( :r ) ; sh:property [ sh:path :q ] ] .",
            "properties: { ex:p: { shape: { closed: true, properties: { ex:q: { card: 0..* }, ex:r: { card: 0..* } } }, card: 0..* } }",
        );
    }

    #[test]
    fn lists_of_classes_datatypes_and_node_kinds_are_unions() {
        for (list, union) in [
            ("sh:class ( :A :B )", "sh:or ( [ sh:class :A ] [ sh:class :B ] )"),
            (
                "sh:datatype ( :a :b )",
                "sh:or ( [ sh:datatype :a ] [ sh:datatype :b ] )",
            ),
            (
                "sh:nodeKind ( sh:IRI sh:Literal )",
                "sh:or ( [ sh:nodeKind sh:IRI ] [ sh:nodeKind sh:Literal ] )",
            ),
        ] {
            let [list, union] = [list, union].map(|constraint| {
                let shapes = format!(":S a sh:NodeShape ; sh:property [ sh:path :p ; {constraint} ] .");
                convert(ConversionOptions::new(), &shapes).unwrap().shapes().clone()
            });
            assert_eq!(list, union);
        }
    }

    #[test]
    fn blank_nodes_that_need_a_label_keep_it() {
        let labels = |shapes: &str| {
            let coshamo = convert(ConversionOptions::new().with_conformance_only(true), shapes).unwrap();
            assert_eq!(coshamo.shapes()[0].properties().len(), 0);
            coshamo.shapes().len()
        };
        assert_eq!(labels(":S sh:or ( _:t :S ) . _:t sh:nodeKind sh:IRI ."), 1);
        assert_eq!(labels(":S sh:node _:t . _:t sh:nodeKind sh:IRI ."), 1);
        // Recursive
        let recursive = ":S a sh:NodeShape . _:t sh:or ( [ sh:path :p ; sh:node _:t ] [ sh:nodeKind sh:IRI ] ) .";
        assert_eq!(labels(recursive), 2);
        // With two references
        assert_eq!(
            labels(":S sh:not _:t ; sh:class :C ; sh:or ( _:t :S ) . _:t sh:nodeKind sh:IRI ."),
            2
        );
        assert_eq!(
            labels(":S a sh:NodeShape . _:t sh:nodeKind sh:IRI ; sh:targetNode :n ."),
            2
        );
    }

    #[test]
    fn value_constraints_can_be_ignored() {
        let options = ConversionOptions::new().with_ignore_value_constraints(true);
        let shapes = ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:in ( 1 2 ) ; sh:maxCount 1 ] .";
        let coshamo = convert(options, shapes).unwrap();
        let property = coshamo.shapes()[0].properties()[0].clone();
        assert_eq!(
            property,
            Property::new(ValueConstraint::Any, Cardinality::new(0, Some(1)))
        );
    }

    #[test]
    fn property_ids_do_not_clash_with_shape_labels() {
        let coshamo = CoShaMo::from_yaml(
            "shapes: { _:property1: { properties: { <http://e.org/p>: { shape: _:property2 }, <http://e.org/q>: { shape: _:property2 } } }, _:property2: {} }",
        )
        .unwrap();
        let schema = coshamo2shacl(&coshamo).unwrap();
        let again = Shacl2CoShaMo::default().convert(&schema).unwrap();
        assert_eq!(again.shapes(), coshamo.shapes());
    }

    #[test]
    fn references_to_missing_shapes_are_errors() {
        let coshamo =
            CoShaMo::from_yaml("shapes: { _:s: { properties: { <http://e.org/p>: { shape: _:missing } } } }").unwrap();
        assert!(coshamo2shacl(&coshamo).is_err());
    }
}

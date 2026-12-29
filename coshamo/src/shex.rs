//! Conversions between CoShaMo and ShEx.

use crate::TripleExpr;
use crate::facet::exact_length;
use crate::stem::{literals_with_text, text_of_literals};
use crate::{
    Annotations, Bound, Cardinality, CoShaMo, CoShaMoError, ConversionOptions, Facet, Literal, NodeKind, NonAsserted,
    Obstacle, OrderedSet, Path, Pattern, Property, ReifierBlock, Shape, ShapeLabel, Stem, TripleTerm, TripleValue,
    Value, ValueConstraint,
};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::BaseDirection;
use rudof_rdf::rdf_core::vocabs::RdfVocab;
use shex_ast::ast::{IriRefOrWildcard, LangOrWildcard, StringOrWildcard};
use shex_ast::ast::{
    iri_exclusion::IriExclusion, language_exclusion::LanguageExclusion, literal_exclusion::LiteralExclusion,
};
use shex_ast::{
    Annotation, BNode, NodeConstraint, NumericFacet, ObjectValue, ReifierConstraint, Schema, ShapeDecl, ShapeExpr,
    ShapeExprLabel, ShapeExprWrapper, StringFacet, TripleTermConstraint, TripleTermPredicate, TripleTermValue,
    ValueSetValue, XsFacet,
};
use std::collections::{BTreeSet, HashMap};

type Result<T> = std::result::Result<T, CoShaMoError>;

/// Converts ShEx schemas to CoShaMo.
#[derive(Clone, Debug, Default)]
pub struct ShEx2CoShaMo {
    options: ConversionOptions,
}

impl ShEx2CoShaMo {
    pub fn new(options: ConversionOptions) -> Self {
        ShEx2CoShaMo { options }
    }

    pub fn convert(&self, schema: &Schema) -> Result<CoShaMo> {
        let options = &self.options;
        options.unsupported_if(schema.imports().is_some(), "ShEx IMPORT")?;
        options.unsupported_if(schema.start_actions().is_some(), "ShEx start actions")?;

        let prefixmap = schema.prefixmap().unwrap_or_default();
        let mut coshamo = CoShaMo::new().with_prefixmap(prefixmap.clone());
        let mut shapes = schema.shapes().unwrap_or_default();
        include_triple_exprs(&mut shapes);
        let mut context = Context::new(&prefixmap);
        for decl in &shapes {
            let label = convert_label(decl.id(), &prefixmap)?;
            context.shapes.insert(label, &decl.shape_expr);
        }
        for decl in &shapes {
            options.unsupported_if(decl.is_abstract, "ShEx ABSTRACT")?;
            coshamo.add_shape(
                convert_label(decl.id(), &prefixmap)?,
                self.convert_labelled(&decl.shape_expr, &context)?,
            )?;
        }
        let start = schema.start().map(|start| self.convert_shape_expr(&start, &context));
        let coshamo = coshamo.with_start(start.transpose()?);
        let extended = coshamo.extended_shapes();
        for decl in &shapes {
            if extended.contains(&convert_label(decl.id(), &prefixmap)?) {
                self.check_extended(&decl.shape_expr)?;
            }
        }
        Ok(coshamo)
    }

    /// `EXTENDS` ignores the `EXTRA` of the extended shape, and evaluates its other shapes only with
    /// some triples. The model does not have these differences.
    fn check_extended(&self, shape_expr: &ShapeExpr) -> Result<()> {
        let is_extra = |e: &ShapeExpr| matches!(e, ShapeExpr::Shape(shape) if is_not_empty(&shape.extra));
        let shape_exprs = match shape_expr {
            ShapeExpr::ShapeAnd { shape_exprs } => shape_exprs.iter().map(|e| &e.se).collect(),
            other => vec![other],
        };
        self.options.unsupported_if(
            shape_exprs.iter().any(|e| is_extra(e)),
            "ShEx EXTENDS of a shape with EXTRA",
        )?;
        let others = shape_exprs
            .iter()
            .filter(|e| !matches!(e, ShapeExpr::NodeConstraint(_)));
        self.options.unsupported_if(
            others.count() > 1,
            "ShEx EXTENDS of a shape with other shapes about the same node",
        )
    }

    /// Converts one shape. `prefixmap` resolves its prefixed names.
    pub fn convert_shape(&self, shape_expr: &ShapeExpr, prefixmap: &PrefixMap) -> Result<Shape> {
        self.convert_labelled(shape_expr, &Context::new(prefixmap))
    }

    fn convert_labelled(&self, shape_expr: &ShapeExpr, context: &Context) -> Result<Shape> {
        let mut shape_expr = shape_expr.clone();
        let annotations = convert_annotations(&take_annotations(&mut shape_expr), context.prefixmap)?;
        let shape = match &shape_expr {
            // As a class, the shape would hide the property rdf:type
            ShapeExpr::Shape(shape) if self.options.lossy() => self.convert_triple_constraints(shape, context)?,
            _ => self.convert_shape_expr(&shape_expr, context)?.into(),
        };
        Ok(shape.with_annotations(annotations))
    }

    fn convert_triple_constraints(&self, shape: &shex_ast::Shape, context: &Context) -> Result<Shape> {
        let options = &self.options;
        let prefixmap = context.prefixmap;
        options.unsupported_if(is_not_empty(&shape.sem_acts), "ShEx semantic actions")?;
        options.unsupported_info_if(
            is_not_empty(&shape.annotations),
            "ShEx annotations of a shape without a label",
        )?;

        let extends = shape.extends.iter().flatten();
        let extends = extends.map(|label| convert_label(label, prefixmap));
        let mut result = Shape::new()
            .with_closed(shape.is_closed())
            .with_closed_non_asserted(shape.is_closed_non_asserted())
            .with_extends(extends.collect::<Result<Vec<_>>>()?);
        let mut expression = match shape.triple_expr() {
            Some(triple_expr) => self.convert_triple_expr(&triple_expr, &context.for_shape(shape)?)?,
            None => TripleExpr::each_of([], Cardinality::ONE),
        };
        let extra = shape.extra.iter().flatten().map(|extra| (extra, false));
        let extra_non_asserted = shape.extra_non_asserted.iter().flatten().map(|extra| (extra, true));
        for (extra, non_asserted) in extra.chain(extra_non_asserted) {
            let path = convert_path(extra, None, non_asserted, prefixmap)?;
            // The model has no value for the triples of one predicate that do not match a wildcard
            let has_wildcard = expression.paths().iter().any(|p| *p != path && p.overlaps(&path));
            options.unsupported_if(has_wildcard, "ShEx EXTRA NONASSERTED with NONASSERTED . in the shape")?;
            // Without a constraint on the predicate, EXTRA has no effect
            if expression.paths().contains(&path) {
                expression = expression.with_extra(path);
            } else {
                options.unsupported_if(
                    is_not_empty(&shape.extends),
                    "ShEx EXTENDS with an EXTRA predicate that the shape does not constrain",
                )?;
            }
        }
        result.add_triple_expr(expression);
        if let Some(triple_expr) = &shape.triple_expr() {
            let mut paths = Vec::new();
            add_paths(triple_expr, &context.for_shape(shape)?, &mut paths)?;
            result.sort_properties(&paths);
        }
        Ok(result)
    }

    fn convert_triple_expr(&self, triple_expr: &shex_ast::TripleExpr, context: &Context) -> Result<TripleExpr> {
        let options = &self.options;
        match triple_expr {
            shex_ast::TripleExpr::EachOf {
                expressions,
                min,
                max,
                sem_acts,
                annotations,
                ..
            }
            | shex_ast::TripleExpr::OneOf {
                expressions,
                min,
                max,
                sem_acts,
                annotations,
                ..
            } => {
                options.unsupported_if(is_not_empty(sem_acts), "ShEx semantic actions")?;
                options.unsupported_info_if(is_not_empty(annotations), "ShEx annotations of a group")?;
                let expressions = expressions.iter().map(|e| self.convert_triple_expr(&e.te, context));
                let expressions = expressions.collect::<Result<Vec<_>>>()?;
                let cardinality = convert_cardinality(*min, *max)?;
                Ok(match triple_expr {
                    shex_ast::TripleExpr::OneOf { .. } => TripleExpr::one_of(expressions, cardinality),
                    _ => TripleExpr::each_of(expressions, cardinality),
                })
            },
            shex_ast::TripleExpr::TripleConstraint {
                negated,
                inverse,
                non_asserted,
                predicate,
                value_expr,
                min,
                max,
                reifiers,
                sem_acts,
                annotations,
                ..
            } => {
                options.unsupported_if(*negated == Some(true), "ShEx negated triple constraints")?;
                options.unsupported_if(is_not_empty(sem_acts), "ShEx semantic actions")?;
                let value = match value_expr {
                    Some(value_expr) if !options.ignore_value_constraints() => {
                        self.convert_shape_expr(value_expr, context)?
                    },
                    _ => ValueConstraint::Any,
                };
                let mut blocks = Vec::new();
                if !options.ignore_value_constraints() {
                    for block in reifiers.iter().flatten() {
                        let reifier = block.shape_expr.as_ref().map(|e| self.convert_shape_expr(e, context));
                        blocks.push(ReifierBlock {
                            reifier: reifier.transpose()?.unwrap_or_default(),
                            cardinality: convert_cardinality(block.min, block.max)?,
                        });
                    }
                }
                let annotations = annotations.as_deref().unwrap_or_default();
                let property = Property::new(value, convert_cardinality(*min, *max)?)
                    .with_reifiers(blocks)
                    .with_annotations(convert_annotations(annotations, context.prefixmap)?);
                let path = match predicate {
                    Some(predicate) => {
                        convert_path(predicate, *inverse, *non_asserted == Some(true), context.prefixmap)?
                    },
                    None => context.wildcard(),
                };
                Ok(TripleExpr::Property(path, property))
            },
            shex_ast::TripleExpr::Ref(_) => Err(CoShaMoError::not_implemented("ShEx triple expression references (&)")),
        }
    }

    fn convert_shape_expr(&self, shape_expr: &ShapeExpr, context: &Context) -> Result<ValueConstraint> {
        let prefixmap = context.prefixmap;
        let convert_all = |shape_exprs: &[ShapeExprWrapper]| {
            let constraints = shape_exprs.iter().map(|e| self.convert_shape_expr(&e.se, context));
            constraints.collect::<Result<Vec<_>>>()
        };
        match shape_expr {
            ShapeExpr::Ref(label) => Ok(ValueConstraint::Ref(convert_label(label, prefixmap)?)),
            ShapeExpr::ShapeAnd { shape_exprs } => Ok(ValueConstraint::and_as_written(convert_all(shape_exprs)?)),
            ShapeExpr::ShapeOr { shape_exprs } => Ok(ValueConstraint::or(convert_all(shape_exprs)?)),
            ShapeExpr::ShapeNot { shape_expr } => Ok(self.convert_shape_expr(&shape_expr.se, context)?.negate()),
            ShapeExpr::Shape(shape) => match convert_class(shape, prefixmap)? {
                Some(class) => Ok(ValueConstraint::Class(class)),
                None => Ok(self.convert_triple_constraints(shape, context)?.into()),
            },
            ShapeExpr::TripleTermConstraint(ttc) => self.convert_triple_term(ttc, context),
            ShapeExpr::External => {
                self.options.unsupported_constraint("ShEx EXTERNAL")?;
                Ok(ValueConstraint::Any)
            },
            ShapeExpr::NodeConstraint(nc) => self.convert_node_constraint(nc, prefixmap),
        }
    }

    fn convert_triple_term(&self, ttc: &TripleTermConstraint, context: &Context) -> Result<ValueConstraint> {
        let options = &self.options;
        options.unsupported_if(is_not_empty(&ttc.sem_acts), "ShEx semantic actions")?;
        options.unsupported_info_if(is_not_empty(&ttc.annotations), "ShEx annotations of a triple term")?;
        let convert = |part: &Option<Box<ShapeExprWrapper>>| match part {
            Some(part) => self.convert_shape_expr(&part.se, context),
            None => Ok(ValueConstraint::Any),
        };
        let predicate = match &ttc.predicate {
            None => ValueConstraint::Any,
            Some(TripleTermPredicate::IriRef(iri)) => {
                ValueConstraint::Values(OrderedSet::from([Value::Iri(resolve(iri, context.prefixmap)?)]))
            },
            Some(TripleTermPredicate::Values(nc)) => self.convert_node_constraint(nc, context.prefixmap)?,
        };
        Ok(TripleTerm {
            subject: convert(&ttc.subject)?,
            predicate,
            object: convert(&ttc.object)?,
            asserted: ttc.asserted,
        }
        .into())
    }

    fn convert_node_constraint(&self, nc: &NodeConstraint, prefixmap: &PrefixMap) -> Result<ValueConstraint> {
        let datatype = nc.datatype().map(|d| resolve(&d, prefixmap)).transpose()?;
        let values = nc
            .values()
            .map(|values| convert_values(&values, prefixmap))
            .transpose()?;
        let mut facets = Vec::new();
        for facet in nc.facets().iter().flatten() {
            facets.extend(convert_facet(facet)?);
        }
        if nc.node_kind() == Some(shex_ast::NodeKind::BNode) && facets.iter().any(Facet::is_string_facet) {
            self.options.unsupported_constraint(FACETS_ON_BLANK_NODES)?;
            facets.retain(|facet| !facet.is_string_facet());
        }
        let value = ValueConstraint::and(
            datatype
                .map(ValueConstraint::Datatype)
                .into_iter()
                .chain(nc.node_kind().map(|nk| ValueConstraint::NodeKind(nk.into())))
                .chain(values)
                .chain(facets.into_iter().map(ValueConstraint::Facet)),
        );
        let options = &self.options;
        options.unsupported_if(is_not_empty(&nc.sem_acts()), "ShEx semantic actions")?;
        options.unsupported_info_if(is_not_empty(&nc.annotations()), "ShEx annotations of a node constraint")?;
        Ok(value)
    }
}

/// What the conversion of a shape needs to know about the rest of the schema.
struct Context<'a> {
    prefixmap: &'a PrefixMap,
    shapes: HashMap<ShapeLabel, &'a ShapeExpr>,
    /// The predicates that `NONASSERTED .` does not match in the current shape.
    mentioned: BTreeSet<IriS>,
}

impl<'a> Context<'a> {
    fn new(prefixmap: &'a PrefixMap) -> Self {
        Context {
            prefixmap,
            shapes: HashMap::new(),
            mentioned: BTreeSet::new(),
        }
    }

    fn wildcard(&self) -> Path {
        Path::NonAsserted(NonAsserted::Except(self.mentioned.iter().cloned().collect()))
    }

    /// The context of the triple expression of a shape.
    fn for_shape(&self, shape: &shex_ast::Shape) -> Result<Context<'a>> {
        let mut own = Mentioned::default();
        if let Some(expression) = &shape.expression {
            own.add(&expression.te, self.prefixmap)?;
        }
        let mut bases = Mentioned::default();
        let mut visited = BTreeSet::new();
        for label in shape.extends.iter().flatten() {
            self.add_base(&convert_label(label, self.prefixmap)?, &mut bases, &mut visited)?;
        }
        if bases.has_wildcard && !own.predicates.is_subset(&bases.predicates) {
            return Err(CoShaMoError::not_implemented(
                "ShEx EXTENDS of a shape with NONASSERTED . if the extension has another NONASSERTED predicate",
            ));
        }
        own.predicates.append(&mut bases.predicates);
        Ok(Context {
            prefixmap: self.prefixmap,
            shapes: self.shapes.clone(),
            mentioned: own.predicates,
        })
    }

    fn add_base(&self, label: &ShapeLabel, bases: &mut Mentioned, visited: &mut BTreeSet<ShapeLabel>) -> Result<()> {
        if !visited.insert(label.clone()) {
            return Ok(());
        }
        let mut pending: Vec<_> = self.shapes.get(label).copied().into_iter().collect();
        while let Some(shape_expr) = pending.pop() {
            match shape_expr {
                ShapeExpr::Shape(shape) => {
                    if let Some(expression) = &shape.expression {
                        bases.add(&expression.te, self.prefixmap)?;
                    }
                    for label in shape.extends.iter().flatten() {
                        self.add_base(&convert_label(label, self.prefixmap)?, bases, visited)?;
                    }
                },
                ShapeExpr::ShapeAnd { shape_exprs } => pending.extend(shape_exprs.iter().map(|e| &e.se)),
                ShapeExpr::Ref(label) => self.add_base(&convert_label(label, self.prefixmap)?, bases, visited)?,
                _ => {},
            }
        }
        Ok(())
    }
}

/// The predicates of the direct `NONASSERTED` triple constraints.
#[derive(Default)]
struct Mentioned {
    predicates: BTreeSet<IriS>,
    has_wildcard: bool,
}

impl Mentioned {
    fn add(&mut self, triple_expr: &shex_ast::TripleExpr, prefixmap: &PrefixMap) -> Result<()> {
        match triple_expr {
            shex_ast::TripleExpr::EachOf { expressions, .. } | shex_ast::TripleExpr::OneOf { expressions, .. } => {
                expressions.iter().try_for_each(|e| self.add(&e.te, prefixmap))?;
            },
            shex_ast::TripleExpr::TripleConstraint {
                predicate: Some(predicate),
                non_asserted: Some(true),
                inverse: None | Some(false),
                ..
            } => _ = self.predicates.insert(resolve(predicate, prefixmap)?),
            shex_ast::TripleExpr::TripleConstraint { predicate, .. } => self.has_wildcard |= predicate.is_none(),
            shex_ast::TripleExpr::Ref(_) => {},
        }
        Ok(())
    }
}

fn convert_path(predicate: &IriRef, inverse: Option<bool>, non_asserted: bool, prefixmap: &PrefixMap) -> Result<Path> {
    let predicate = resolve(predicate, prefixmap)?;
    Ok(match (inverse == Some(true), non_asserted) {
        (false, false) => Path::Predicate(predicate),
        (true, false) => Path::Inverse(predicate),
        (false, true) => Path::NonAsserted(NonAsserted::Predicate(predicate)),
        (true, true) => Path::NonAsserted(NonAsserted::Inverse(predicate)),
    })
}

/// The paths of an expression, in the order of the schema.
fn add_paths(triple_expr: &shex_ast::TripleExpr, context: &Context, paths: &mut Vec<Path>) -> Result<()> {
    match triple_expr {
        shex_ast::TripleExpr::EachOf { expressions, .. } | shex_ast::TripleExpr::OneOf { expressions, .. } => {
            expressions.iter().try_for_each(|e| add_paths(&e.te, context, paths))?;
        },
        shex_ast::TripleExpr::TripleConstraint {
            predicate: Some(predicate),
            inverse,
            non_asserted,
            ..
        } => {
            let non_asserted = *non_asserted == Some(true);
            paths.push(convert_path(predicate, *inverse, non_asserted, context.prefixmap)?);
        },
        shex_ast::TripleExpr::TripleConstraint { predicate: None, .. } => paths.push(context.wildcard()),
        shex_ast::TripleExpr::Ref(_) => {},
    }
    Ok(())
}

/// Removes the annotations of a shape with a label. In `IRI AND { ... }`, they are after one of the
/// operands.
fn take_annotations(shape_expr: &mut ShapeExpr) -> Vec<Annotation> {
    match shape_expr {
        ShapeExpr::Shape(shape) => shape.annotations.take().unwrap_or_default(),
        ShapeExpr::NodeConstraint(nc) => {
            let annotations = nc.annotations().unwrap_or_default();
            *nc = std::mem::take(nc).with_annotations(None);
            annotations
        },
        ShapeExpr::TripleTermConstraint(ttc) => ttc.annotations.take().unwrap_or_default(),
        ShapeExpr::ShapeAnd { shape_exprs } => shape_exprs
            .iter_mut()
            .flat_map(|e| take_annotations(&mut e.se))
            .collect(),
        ShapeExpr::ShapeOr { .. } | ShapeExpr::ShapeNot { .. } | ShapeExpr::External | ShapeExpr::Ref(_) => Vec::new(),
    }
}

fn convert_annotations(annotations: &[Annotation], prefixmap: &PrefixMap) -> Result<Annotations> {
    let mut result = Annotations::new();
    for annotation in annotations {
        let value = convert_object_value(&annotation.object(), prefixmap)?;
        result.add(resolve(&annotation.predicate(), prefixmap)?, value);
    }
    Ok(result)
}

fn convert_object_value(value: &ObjectValue, prefixmap: &PrefixMap) -> Result<Value> {
    Ok(match value {
        ObjectValue::IriRef(iri) => Value::Iri(resolve(iri, prefixmap)?),
        ObjectValue::Literal(literal) => Value::Literal(Literal::from_concrete(literal, prefixmap)?),
        ObjectValue::TripleTerm(triple) => Value::from(TripleValue {
            subject: resolve(&triple.subject, prefixmap)?,
            predicate: resolve(&triple.predicate, prefixmap)?,
            object: convert_object_value(&triple.object, prefixmap)?,
        }),
    })
}

fn to_annotations(annotations: &Annotations) -> Option<Vec<Annotation>> {
    let annotations = annotations
        .iter()
        .map(|(predicate, value)| Annotation::new(IriRef::iri(predicate.clone()), to_object_value(value)));
    Some(annotations.collect::<Vec<_>>()).filter(|a| !a.is_empty())
}

fn to_object_value(value: &Value) -> ObjectValue {
    match value {
        Value::Iri(iri) => ObjectValue::IriRef(IriRef::iri(iri.clone())),
        Value::Literal(literal) => ObjectValue::literal(literal.to_concrete()),
        Value::TripleTerm(triple) => ObjectValue::triple_term(TripleTermValue::new(
            IriRef::iri(triple.subject.clone()),
            IriRef::iri(triple.predicate.clone()),
            to_object_value(&triple.object),
        )),
    }
}

/// The class `C` of the shape `EXTRA a { a [ :C ] }`.
fn convert_class(shape: &shex_ast::Shape, prefixmap: &PrefixMap) -> Result<Option<IriS>> {
    let Some(shex_ast::TripleExpr::TripleConstraint {
        id: None,
        negated: None | Some(false),
        inverse: None | Some(false),
        non_asserted: None | Some(false),
        predicate: Some(predicate),
        value_expr: Some(value_expr),
        min,
        max,
        reifiers: None,
        sem_acts: None,
        annotations: None,
    }) = shape.triple_expr()
    else {
        return Ok(None);
    };
    let ShapeExpr::NodeConstraint(nc) = &*value_expr else {
        return Ok(None);
    };
    let values = nc.values().unwrap_or_default();
    let [ValueSetValue::ObjectValue(ObjectValue::IriRef(class))] = values.as_slice() else {
        return Ok(None);
    };
    let only_values = *nc == NodeConstraint::new().with_values(vec![ValueSetValue::iri(class.clone())]);
    let rdf_type = IriS::rdf_type();
    if resolve(&predicate, prefixmap)? != rdf_type
        || convert_cardinality(min, max)? != Cardinality::ONE
        || !only_values
        || shape.is_closed()
        || shape.is_closed_non_asserted()
        || is_not_empty(&shape.extra_non_asserted)
        || is_not_empty(&shape.extends)
        || is_not_empty(&shape.sem_acts)
        || is_not_empty(&shape.annotations)
    {
        return Ok(None);
    }
    for extra in shape.extra.iter().flatten() {
        if resolve(extra, prefixmap)? == rdf_type {
            return Ok(Some(resolve(class, prefixmap)?));
        }
    }
    Ok(None)
}

fn convert_values(value_set: &[ValueSetValue], prefixmap: &PrefixMap) -> Result<ValueConstraint> {
    let iri_stem = |iri: &IriRef| Ok::<_, CoShaMoError>(ValueConstraint::from(Stem::Iri(resolve(iri, prefixmap)?)));
    let literal_stem = |stem: &str| ValueConstraint::from(Stem::Literal(stem.to_owned()));
    let mut values = OrderedSet::new();
    let mut values_position = None;
    let mut others = Vec::new();
    for value in value_set {
        others.push(match value {
            ValueSetValue::ObjectValue(value) => {
                values_position.get_or_insert(others.len());
                values.insert(convert_object_value(value, prefixmap)?);
                continue;
            },
            ValueSetValue::IriStem { stem } => iri_stem(stem)?,
            ValueSetValue::IriStemRange { stem, exclusions } => {
                let stem = match stem {
                    IriRefOrWildcard::IriRef(iri) => iri_stem(iri)?,
                    IriRefOrWildcard::Wildcard => ValueConstraint::Any,
                };
                let (mut iris, mut excluded) = (OrderedSet::new(), Vec::new());
                for exclusion in exclusions.iter().flatten() {
                    match exclusion {
                        IriExclusion::Iri(iri) => _ = iris.insert(Value::Iri(resolve(iri, prefixmap)?)),
                        IriExclusion::IriStem(stem) => excluded.push(iri_stem(stem)?),
                    }
                }
                excluded.push(ValueConstraint::Values(iris));
                ValueConstraint::and([stem, ValueConstraint::or(excluded).negate()])
            },
            ValueSetValue::LiteralStem { stem } => literal_stem(stem),
            ValueSetValue::LiteralStemRange { stem, exclusions } => {
                let stem = match stem {
                    StringOrWildcard::String(stem) => literal_stem(stem),
                    StringOrWildcard::Wildcard => ValueConstraint::Any,
                };
                let excluded = exclusions.iter().flatten().map(|exclusion| match exclusion {
                    LiteralExclusion::Literal(text) => literals_with_text(text),
                    LiteralExclusion::LiteralStem(stem) => Ok(literal_stem(stem)),
                });
                let excluded = ValueConstraint::or(excluded.collect::<Result<Vec<_>>>()?);
                ValueConstraint::and([stem, excluded.negate()])
            },
            ValueSetValue::Language {
                language_tag,
                base_direction,
            } => with_direction(ValueConstraint::Language(language_tag.clone()), *base_direction),
            ValueSetValue::LanguageStem { stem, base_direction } => language_or_wildcard(stem, *base_direction),
            ValueSetValue::LanguageStemRange {
                stem,
                base_direction,
                exclusions,
            } => {
                let excluded = exclusions.iter().flatten().map(|exclusion| match exclusion {
                    LanguageExclusion::Language {
                        language_tag,
                        base_direction,
                    } => with_direction(ValueConstraint::Language(language_tag.clone()), *base_direction),
                    LanguageExclusion::LanguageStem { stem, base_direction } => {
                        language_or_wildcard(stem, *base_direction)
                    },
                });
                let excluded = ValueConstraint::or(excluded.collect::<Vec<_>>());
                ValueConstraint::and([language_or_wildcard(stem, *base_direction), excluded.negate()])
            },
        });
    }
    others.insert(values_position.unwrap_or_default(), ValueConstraint::Values(values));
    Ok(ValueConstraint::or(others))
}

/// The value set that represents a constraint, if one is enough.
fn to_value_set(constraint: &ValueConstraint) -> Option<Vec<ValueSetValue>> {
    match constraint {
        ValueConstraint::Values(values) => {
            let values = values
                .iter()
                .map(|value| ValueSetValue::object_value(to_object_value(value)));
            Some(values.collect())
        },
        ValueConstraint::Stem(stem) => Some(vec![to_range(stem, &[])?]),
        ValueConstraint::Language(_) | ValueConstraint::Direction(_) => Some(vec![to_language_range(constraint, &[])?]),
        ValueConstraint::And(_) => {
            let conjuncts = constraint.conjuncts();
            let is_language = |c: &&ValueConstraint| {
                matches!(
                    c,
                    ValueConstraint::Direction(_)
                        | ValueConstraint::Language(_)
                        | ValueConstraint::Stem(Stem::Language(_))
                )
            };
            let (languages, others): (Vec<_>, Vec<_>) = conjuncts.iter().copied().partition(is_language);
            if !languages.is_empty() {
                let language = ValueConstraint::and(languages.into_iter().cloned());
                return Some(vec![to_language_range(&language, &others)?]);
            }
            let (stems, others): (Vec<_>, Vec<_>) = conjuncts
                .into_iter()
                .partition(|c| matches!(c, ValueConstraint::Stem(_)));
            let [ValueConstraint::Stem(stem)] = stems.as_slice() else {
                return None;
            };
            Some(vec![to_range(stem, &others)?])
        },
        ValueConstraint::Or(constraints) => {
            let values = constraints.iter().map(to_value_set).collect::<Option<Vec<_>>>()?;
            Some(values.into_iter().flatten().collect())
        },
        _ => None,
    }
}

/// The constraints that `others` exclude, if all of them are exclusions.
fn to_excluded<'a>(others: &[&'a ValueConstraint]) -> Option<Vec<&'a ValueConstraint>> {
    let mut excluded = Vec::new();
    for other in others {
        match other {
            ValueConstraint::Not(constraint) => match &**constraint {
                ValueConstraint::Or(constraints) => excluded.extend(constraints),
                constraint => excluded.push(constraint),
            },
            _ => return None,
        }
    }
    Some(excluded)
}

/// `@en`, `@en~`, `@--rtl` and `@en--ltr~`: the language, if it is a stem, and the direction.
fn to_language(constraint: &ValueConstraint) -> Option<(LangOrWildcard, bool, Option<BaseDirection>)> {
    let (mut language, mut direction) = (None, None);
    for conjunct in constraint.conjuncts() {
        let is_repeated = match conjunct {
            ValueConstraint::Language(lang) => language.replace((lang.clone(), false)).is_some(),
            ValueConstraint::Stem(Stem::Language(lang)) => language.replace((lang.clone(), true)).is_some(),
            ValueConstraint::Direction(d) => direction.replace(*d).is_some(),
            _ => return None,
        };
        if is_repeated {
            return None;
        }
    }
    match (language, direction) {
        (None, None) => None,
        (None, direction) => Some((LangOrWildcard::AnyLang, true, direction)),
        (Some((lang, is_stem)), direction) => Some((LangOrWildcard::Lang(lang), is_stem, direction)),
    }
}

/// `@en~ - @en-US - @--rtl`, if all the other constraints are exclusions.
fn to_language_range(language: &ValueConstraint, others: &[&ValueConstraint]) -> Option<ValueSetValue> {
    let exclusions = to_excluded(others)?.into_iter().map(|excluded| {
        let (stem, is_stem, base_direction) = to_language(excluded)?;
        Some(match stem {
            LangOrWildcard::Lang(language_tag) if !is_stem => LanguageExclusion::Language {
                language_tag,
                base_direction,
            },
            stem => LanguageExclusion::LanguageStem { stem, base_direction },
        })
    });
    let exclusions = exclusions.collect::<Option<Vec<_>>>()?;
    match to_language(language)? {
        (LangOrWildcard::Lang(language_tag), false, base_direction) => {
            exclusions.is_empty().then_some(ValueSetValue::Language {
                language_tag,
                base_direction,
            })
        },
        (stem, _, base_direction) if exclusions.is_empty() => {
            Some(ValueSetValue::LanguageStem { stem, base_direction })
        },
        (stem, _, base_direction) => Some(ValueSetValue::LanguageStemRange {
            stem,
            base_direction,
            exclusions: Some(exclusions),
        }),
    }
}

/// `ex:a~ - ex:a1 - ex:a2~`, if all the other constraints are exclusions.
fn to_range(stem: &Stem, others: &[&ValueConstraint]) -> Option<ValueSetValue> {
    let excluded = to_excluded(others)?;
    let is_empty = excluded.is_empty();
    Some(match stem {
        Stem::Iri(iri) => {
            let mut exclusions = Vec::new();
            for constraint in excluded {
                match constraint {
                    ValueConstraint::Stem(Stem::Iri(iri)) => {
                        exclusions.push(IriExclusion::IriStem(IriRef::iri(iri.clone())));
                    },
                    ValueConstraint::Values(values) => {
                        for value in values {
                            let Value::Iri(iri) = value else { return None };
                            exclusions.push(IriExclusion::Iri(IriRef::iri(iri.clone())));
                        }
                    },
                    _ => return None,
                }
            }
            let stem = IriRef::iri(iri.clone());
            if is_empty {
                ValueSetValue::IriStem { stem }
            } else {
                ValueSetValue::IriStemRange {
                    stem: IriRefOrWildcard::IriRef(stem),
                    exclusions: Some(exclusions),
                }
            }
        },
        Stem::Literal(text) => {
            let exclusions = excluded.into_iter().map(|constraint| match constraint {
                ValueConstraint::Stem(Stem::Literal(stem)) => Some(LiteralExclusion::LiteralStem(stem.clone())),
                other => text_of_literals(other).map(LiteralExclusion::Literal),
            });
            let exclusions = exclusions.collect::<Option<Vec<_>>>()?;
            if is_empty {
                ValueSetValue::literal_stem(text.clone())
            } else {
                ValueSetValue::string_stem_range(text.clone(), exclusions)
            }
        },
        Stem::Language(_) => to_language_range(&stem.clone().into(), others)?,
    })
}

fn with_direction(language: ValueConstraint, direction: Option<BaseDirection>) -> ValueConstraint {
    ValueConstraint::and([language].into_iter().chain(direction.map(ValueConstraint::Direction)))
}

fn language_or_wildcard(stem: &LangOrWildcard, direction: Option<BaseDirection>) -> ValueConstraint {
    match stem {
        LangOrWildcard::Lang(lang) => with_direction(Stem::Language(lang.clone()).into(), direction),
        LangOrWildcard::AnyLang | LangOrWildcard::Wildcard if direction.is_some() => {
            with_direction(ValueConstraint::Any, direction)
        },
        LangOrWildcard::AnyLang => ValueConstraint::Datatype(IriS::new_unchecked(RdfVocab::RDF_LANG_STRING)),
        LangOrWildcard::Wildcard => ValueConstraint::Any,
    }
}

fn convert_facet(facet: &XsFacet) -> Result<Vec<Facet>> {
    let length = |n: usize| {
        u32::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
            cardinality: n.to_string(),
        })
    };
    Ok(match facet {
        XsFacet::StringFacet(facet) => match facet {
            StringFacet::Length(n) => vec![Facet::MinLength(length(*n)?), Facet::MaxLength(length(*n)?)],
            StringFacet::MinLength(n) => vec![Facet::MinLength(length(*n)?)],
            StringFacet::MaxLength(n) => vec![Facet::MaxLength(length(*n)?)],
            StringFacet::Pattern(pattern) => {
                let flags = pattern.flags().unwrap_or_default();
                vec![Facet::Pattern(Pattern::new(pattern.regex(), flags)?)]
            },
        },
        XsFacet::NumericFacet(facet) => vec![match facet {
            NumericFacet::MinInclusive(n) => Facet::MinInclusive(Bound::from_number(n)),
            NumericFacet::MinExclusive(n) => Facet::MinExclusive(Bound::from_number(n)),
            NumericFacet::MaxInclusive(n) => Facet::MaxInclusive(Bound::from_number(n)),
            NumericFacet::MaxExclusive(n) => Facet::MaxExclusive(Bound::from_number(n)),
            NumericFacet::TotalDigits(n) => Facet::TotalDigits(length(*n)?),
            NumericFacet::FractionDigits(n) => Facet::FractionDigits(length(*n)?),
        }],
    })
}

/// Replaces the references `&:e` with the triple expressions. It leaves the references to unknown
/// expressions, and some of the references of a cycle.
fn include_triple_exprs(shapes: &mut [ShapeDecl]) {
    let mut definitions = HashMap::new();
    let visit = |shapes: &mut [ShapeDecl], f: &mut dyn FnMut(&mut shex_ast::TripleExpr)| {
        shapes
            .iter_mut()
            .for_each(|decl| for_each_triple_expr(&mut decl.shape_expr, f));
    };
    let mut has_references = false;
    visit(shapes, &mut |triple_expr| match triple_expr {
        shex_ast::TripleExpr::Ref(_) => has_references = true,
        shex_ast::TripleExpr::EachOf { id, .. }
        | shex_ast::TripleExpr::OneOf { id, .. }
        | shex_ast::TripleExpr::TripleConstraint { id, .. } => {
            if let Some(id) = id.clone() {
                definitions.insert(id, triple_expr.clone());
            }
        },
    });
    // An expression can have references to others, but not to itself
    for _ in 0..definitions.len() {
        if !std::mem::take(&mut has_references) {
            break;
        }
        visit(shapes, &mut |triple_expr| {
            if let shex_ast::TripleExpr::Ref(label) = triple_expr {
                has_references = true;
                if let Some(definition) = definitions.get(label) {
                    *triple_expr = definition.clone();
                }
            }
        });
    }
}

/// Calls `f` with each triple expression, after the ones that it contains.
fn for_each_triple_expr(shape_expr: &mut ShapeExpr, f: &mut dyn FnMut(&mut shex_ast::TripleExpr)) {
    fn visit(triple_expr: &mut shex_ast::TripleExpr, f: &mut dyn FnMut(&mut shex_ast::TripleExpr)) {
        match triple_expr {
            shex_ast::TripleExpr::EachOf { expressions, .. } | shex_ast::TripleExpr::OneOf { expressions, .. } => {
                expressions.iter_mut().for_each(|e| visit(&mut e.te, f));
            },
            shex_ast::TripleExpr::TripleConstraint {
                value_expr, reifiers, ..
            } => {
                if let Some(value_expr) = value_expr {
                    for_each_triple_expr(value_expr, f);
                }
                let blocks = reifiers.iter_mut().flatten();
                for shape_expr in blocks.filter_map(|block| block.shape_expr.as_mut()) {
                    for_each_triple_expr(shape_expr, f);
                }
            },
            shex_ast::TripleExpr::Ref(_) => {},
        }
        f(triple_expr);
    }
    match shape_expr {
        ShapeExpr::ShapeAnd { shape_exprs } | ShapeExpr::ShapeOr { shape_exprs } => {
            shape_exprs.iter_mut().for_each(|e| for_each_triple_expr(&mut e.se, f));
        },
        ShapeExpr::ShapeNot { shape_expr } => for_each_triple_expr(&mut shape_expr.se, f),
        ShapeExpr::Shape(shape) => {
            if let Some(expression) = &mut shape.expression {
                visit(&mut expression.te, f);
            }
        },
        ShapeExpr::TripleTermConstraint(ttc) => {
            for part in [&mut ttc.subject, &mut ttc.object].into_iter().flatten() {
                for_each_triple_expr(&mut part.se, f);
            }
        },
        ShapeExpr::Ref(_) | ShapeExpr::External | ShapeExpr::NodeConstraint(_) => {},
    }
}

/// In ShEx, the facets of a blank node are about its label, which has no meaning in RDF.
const FACETS_ON_BLANK_NODES: &str = "string facets on blank nodes";

/// Converts a model to a ShEx schema with the default options of [`CoShaMo2ShEx`].
pub fn coshamo2shex(coshamo: &CoShaMo) -> Result<Schema> {
    CoShaMo2ShEx::default().convert(coshamo)
}

/// Converts models to ShEx schemas.
///
/// ShEx schemas have no targets, so by default the target classes are not in the result.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoShaMo2ShEx {
    target_class_constraints: bool,
}

impl CoShaMo2ShEx {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a constraint to each shape with target classes: a node must have one of them as its
    /// `rdf:type`.
    #[must_use]
    pub fn with_target_class_constraints(mut self, enabled: bool) -> Self {
        self.target_class_constraints = enabled;
        self
    }

    /// It first checks the property paths and the constraints on sets of values, with
    /// [`CoShaMo::shex_obstacles`].
    pub fn convert(&self, coshamo: &CoShaMo) -> Result<Schema> {
        let obstacles = coshamo.shex_obstacles();
        if !obstacles.is_empty() {
            return Err(CoShaMoError::NotInShEx { obstacles });
        }
        let prefixmap = coshamo.prefixmap().clone().without_rich_qualifying();
        let start = coshamo.start().map(|start| to_shape_expr(start, coshamo)).transpose()?;
        let mut schema = Schema::default().with_prefixmap(Some(prefixmap)).with_start(start);
        let extended = coshamo.extended_shapes();
        for (label, shape) in coshamo.shapes() {
            // `EXTENDS` ignores the `EXTRA` of the extended shape
            let use_extra = !extended.contains(label);
            schema.add_shape(label.into(), self.convert_shape(shape, use_extra, coshamo)?, false);
        }
        Ok(schema)
    }

    fn convert_shape(&self, shape: &Shape, use_extra: bool, coshamo: &CoShaMo) -> Result<ShapeExpr> {
        let mut constraints = Vec::new();
        let wildcard = Wildcard::new(shape, coshamo)?;
        // In one shape, two expressions on the same path would match different triples
        let own = shape.properties().keys().filter(|path| wildcard.accepts_path(path));
        let mut paths: BTreeSet<Path> = own.cloned().collect();
        let mut others = Vec::new();
        let mut extra = BTreeSet::new();
        // A triple constraint has one list of blocks for the reifiers
        let mut members = Vec::new();
        let mut other_reifiers = Vec::new();
        for member in shape.members() {
            match member {
                TripleExpr::Property(path, property) => {
                    let mut properties = split_reifiers(property).into_iter();
                    members.extend(properties.next().map(|p| TripleExpr::Property(path.clone(), p)));
                    other_reifiers.extend(properties.map(|p| TripleExpr::Property(path.clone(), p)));
                },
                group => members.push(group),
            }
        }
        for expression in &members {
            if !wildcard.accepts(expression) {
                others.push(expression);
            } else if let TripleExpr::Property(path, property) = expression {
                constraints.push(to_triple_constraint(path, property, coshamo)?);
            } else if expression.paths().is_disjoint(&paths) {
                paths.extend(expression.paths());
                let (expression, others) = if use_extra {
                    expression.split_extra()
                } else {
                    (expression.clone(), BTreeSet::new())
                };
                constraints.push(to_triple_expr(&expression, coshamo)?);
                extra.extend(others);
            } else {
                others.push(expression);
            }
        }
        let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
        let missing: BTreeSet<_> = others.iter().flat_map(|e| e.paths()).collect();
        for path in missing.difference(&paths) {
            let is_missing = match path {
                Path::Predicate(_) => shape.closed(),
                Path::NonAsserted(NonAsserted::Predicate(_)) => shape.closed_non_asserted(),
                Path::NonAsserted(NonAsserted::Except(_)) if shape.closed_non_asserted() => {
                    return Err(CoShaMoError::not_implemented(format!(
                        "ShEx CLOSED NONASSERTED in a shape with {path} and another constraint on the same triples"
                    )));
                },
                _ => false,
            };
            if is_missing {
                constraints.push(to_triple_constraint(path, &any, coshamo)?);
            }
        }
        others.extend(&other_reifiers);
        constraints.extend(wildcard.exclusions(shape.closed_non_asserted(), coshamo)?);
        if self.target_class_constraints && !shape.target_classes().is_empty() {
            let rdf_type = Path::from(IriS::rdf_type());
            match shape.properties().get(&rdf_type) {
                None if !shape.expressions().iter().any(|e| e.paths().contains(&rdf_type)) => {
                    extra.insert(rdf_type.clone());
                },
                // This constraint matches the other types
                Some(p) if *p == Property::new(ValueConstraint::Any, Cardinality::ANY) => {},
                _ => {
                    return Err(CoShaMoError::not_implemented(
                        "a constraint for the target classes of a shape that also constrains rdf:type",
                    ));
                },
            }
            constraints.push(type_constraint(shape.target_classes()));
        }
        let triple_expr = match constraints.len() {
            0 | 1 => constraints.pop(),
            _ => Some(shex_ast::TripleExpr::each_of(constraints)),
        };
        if !shape.extends().is_empty() && !others.is_empty() {
            return Err(CoShaMoError::not_implemented(
                "ShEx EXTENDS in a shape with several constraints on a predicate",
            ));
        }
        let is_any = triple_expr.is_none()
            && !shape.is_closed_for_some_triples()
            && shape.extends().is_empty()
            && shape.annotations().is_empty();
        let extends = Some(shape.extends().iter().map(Into::into).collect::<Vec<_>>()).filter(|e| !e.is_empty());
        let closed = shape.closed().then_some(true);
        let closed_non_asserted = shape.closed_non_asserted().then_some(true);
        let triples = ShapeExpr::shape(
            to_shape(closed, extra, triple_expr)
                .with_closed_non_asserted(closed_non_asserted)
                .with_extends(extends)
                .with_annotations(to_annotations(shape.annotations())),
        );
        let mut exprs = to_shape_exprs(&shape.constraint().conjuncts(), coshamo)?;
        if !is_any || exprs.is_empty() {
            exprs.insert(shape.position().min(exprs.len()), triples);
        }
        for other in others {
            exprs.push(to_separate_shape(other, coshamo)?);
        }
        Ok(single_or(exprs, ShapeExpr::and))
    }
}

/// The shape `{ e }`.
fn to_separate_shape(expression: &TripleExpr, coshamo: &CoShaMo) -> Result<ShapeExpr> {
    let mut shape = Shape::new();
    shape.add_triple_expr(expression.clone());
    let wildcard = Wildcard::new(&shape, coshamo)?;
    if !wildcard.accepts(expression) {
        return Err(CoShaMoError::not_implemented(format!(
            "different constraints on the same non-asserted triples in the ShEx triple expression {expression}"
        )));
    }
    let (expression, extra) = expression.split_extra();
    let mut constraints = vec![to_triple_expr(&expression, coshamo)?];
    constraints.extend(wildcard.exclusions(false, coshamo)?);
    let triple_expr = match constraints.len() {
        1 => constraints.pop(),
        _ => Some(shex_ast::TripleExpr::each_of(constraints)),
    };
    Ok(ShapeExpr::shape(to_shape(None, extra, triple_expr)))
}

/// The meaning of `NONASSERTED .` in a shape: it does not match the predicates that the shape and
/// its bases mention.
struct Wildcard<'a> {
    /// The predicates that it must not match. `None` if the shape does not need it.
    except: Option<&'a OrderedSet<IriS>>,
    mentioned: BTreeSet<IriS>,
}

impl<'a> Wildcard<'a> {
    fn new(shape: &'a Shape, coshamo: &CoShaMo) -> Result<Self> {
        let mut mentioned = BTreeSet::new();
        let mut candidates = Vec::new();
        for (path, _) in shape.triple_properties() {
            match path {
                Path::NonAsserted(NonAsserted::Predicate(predicate)) => _ = mentioned.insert(predicate.clone()),
                Path::NonAsserted(NonAsserted::Except(except)) => candidates.push(except),
                _ => {},
            }
        }
        let own = mentioned.clone();
        let mut pending: Vec<_> = shape.extends().iter().collect();
        let mut visited = BTreeSet::new();
        while let Some(label) = pending.pop() {
            let Some(base) = coshamo.shape(label).filter(|_| visited.insert(label)) else {
                continue;
            };
            for (path, _) in base.triple_properties() {
                match path {
                    Path::NonAsserted(NonAsserted::Predicate(predicate)) => _ = mentioned.insert(predicate.clone()),
                    Path::NonAsserted(NonAsserted::Except(except)) if own.iter().any(|p| !except.contains(p)) => {
                        return Err(CoShaMoError::not_implemented(format!(
                            "ShEx EXTENDS of a shape with {path} if the extension has another non-asserted predicate"
                        )));
                    },
                    _ => {},
                }
            }
            pending.extend(base.extends());
        }
        let is_valid = |except: &&OrderedSet<IriS>| mentioned.iter().all(|predicate| except.contains(predicate));
        Ok(Wildcard {
            except: candidates.into_iter().find(is_valid),
            mentioned,
        })
    }

    /// False if the wildcard would have another meaning in the expression.
    fn accepts(&self, expression: &TripleExpr) -> bool {
        expression.paths().iter().all(|path| self.accepts_path(path))
    }

    fn accepts_path(&self, path: &Path) -> bool {
        match path {
            Path::NonAsserted(NonAsserted::Except(except)) => self.except == Some(except),
            _ => true,
        }
    }

    /// The triple constraints that mention the rest of the predicates.
    fn exclusions(&self, closed: bool, coshamo: &CoShaMo) -> Result<Vec<shex_ast::TripleExpr>> {
        // A closed shape rejects them
        let cardinality = Cardinality::new(0, closed.then_some(0));
        let property = Property::new(ValueConstraint::Any, cardinality);
        let missing = self
            .except
            .into_iter()
            .flatten()
            .filter(|p| !self.mentioned.contains(p));
        let paths = missing.map(|p| Path::NonAsserted(NonAsserted::Predicate(p.clone())));
        paths
            .map(|path| to_triple_constraint(&path, &property, coshamo))
            .collect()
    }
}

/// The property, and others about the same triples if it needs several lists of blocks.
fn split_reifiers(property: Property) -> Vec<Property> {
    let mut groups = match property.reifier_groups() {
        Some(groups) if groups.len() > 1 => groups.into_iter(),
        _ => return vec![property],
    };
    let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
    let first = property.with_triple(ValueConstraint::Any);
    let first = first.with_reifiers(groups.next().unwrap_or_default());
    let others = groups.map(|group| any.clone().with_reifiers(group));
    std::iter::once(first).chain(others).collect()
}

impl CoShaMo {
    /// The property paths, the constraints on sets of values, such as `uniqueLang`, and the ones on
    /// a triple that are not about its reifiers. ShEx has none of them. The conversion to ShEx can
    /// have other errors, for example for a bound that is not a number.
    pub fn shex_obstacles(&self) -> Vec<Obstacle> {
        fn visit(constraint: &ValueConstraint, reasons: &mut BTreeSet<String>) {
            match constraint {
                ValueConstraint::Shape(shape) => visit_shape(shape, reasons),
                other => other.operands().into_iter().for_each(|c| visit(c, reasons)),
            }
        }
        fn visit_shape(shape: &Shape, reasons: &mut BTreeSet<String>) {
            visit(shape.constraint(), reasons);
            let expressions: Vec<_> = shape.expressions().iter().map(|e| e.split_extra().0).collect();
            let grouped = expressions.iter().flat_map(TripleExpr::properties);
            let grouped = grouped.map(|(path, property)| (path, property, property.reifiers().is_some()));
            let own = shape.properties().iter();
            let own = own.map(|(path, property)| (path, property, property.reifier_groups().is_some()));
            for (path, property, has_blocks) in own.chain(grouped) {
                if !has_blocks {
                    reasons.insert(format!(
                        "a constraint on the triples of {path} that is not a list of blocks for the reifiers"
                    ));
                }
                if path.predicate().is_none() && !matches!(path, Path::NonAsserted(_)) {
                    reasons.insert(format!("the property path {path}, which is not supported in ShEx yet"));
                }
                for constraint in property.set_constraints() {
                    reasons.insert(format!(
                        "the constraint {constraint} on {path}, which is not supported in ShEx yet"
                    ));
                }
                property.constraints().into_iter().for_each(|c| visit(c, reasons));
            }
        }
        let start = self
            .start()
            .map(|start| (ShapeLabel::start(), Shape::from(start.clone())));
        let shapes = self
            .shapes()
            .iter()
            .map(|(label, shape)| (label.clone(), shape.clone()));
        let shapes = shapes.chain(start).flat_map(|(label, shape)| {
            let mut reasons = BTreeSet::new();
            visit_shape(&shape, &mut reasons);
            reasons.into_iter().map(move |reason| Obstacle {
                shape: label.clone(),
                reason,
            })
        });
        shapes.collect()
    }
}

/// `a [ :C1 :C2 ]`. A node can have several of the classes.
fn type_constraint(classes: &OrderedSet<IriS>) -> shex_ast::TripleExpr {
    let values = classes
        .iter()
        .map(|class| ValueSetValue::iri(IriRef::iri(class.clone())))
        .collect();
    let value_expr = ShapeExpr::node_constraint(NodeConstraint::new().with_values(values));
    let (min, max) = if classes.len() > 1 {
        (Some(1), Some(UNBOUNDED))
    } else {
        (None, None)
    };
    let rdf_type = IriRef::iri(IriS::rdf_type());
    shex_ast::TripleExpr::triple_constraint(None, None, rdf_type, Some(value_expr), min, max)
}

/// Builds the operator only if it has several operands.
fn single_or(mut exprs: Vec<ShapeExpr>, operator: fn(Vec<ShapeExpr>) -> ShapeExpr) -> ShapeExpr {
    if exprs.len() == 1 {
        exprs.remove(0)
    } else {
        operator(exprs)
    }
}

/// Each facet goes to the first node constraint that accepts it, for example `xsd:string LENGTH 5`.
fn to_shape_exprs(conjuncts: &[&ValueConstraint], coshamo: &CoShaMo) -> Result<Vec<ShapeExpr>> {
    let (mut string_facets, mut numeric_facets, mut patterns) = (Vec::new(), Vec::new(), Vec::new());
    let length = exact_length(conjuncts);
    string_facets.extend(length.map(|n| XsFacet::length(n as usize)));
    for conjunct in conjuncts {
        match conjunct {
            ValueConstraint::Facet(Facet::MinLength(_) | Facet::MaxLength(_)) if length.is_some() => {},
            ValueConstraint::Facet(facet @ Facet::Pattern(_)) => patterns.push(to_xs_facet(facet)?),
            ValueConstraint::Facet(facet) if facet.is_string_facet() => string_facets.push(to_xs_facet(facet)?),
            ValueConstraint::Facet(facet) => numeric_facets.push(to_xs_facet(facet)?),
            _ => {},
        }
    }
    // A node constraint has at most one pattern
    let mut patterns = patterns.into_iter();
    string_facets.extend(patterns.next());
    let not_blank_node = !string_facets.is_empty() && !excludes_blank_nodes(conjuncts)?;

    let mut exprs = Vec::new();
    for conjunct in conjuncts {
        let mut expr = match conjunct {
            ValueConstraint::Facet(_) => continue,
            other => to_shape_expr(other, coshamo)?,
        };
        if let ShapeExpr::NodeConstraint(nc) = &mut expr {
            let mut facets = std::mem::take(&mut string_facets);
            if !matches!(
                conjunct,
                ValueConstraint::NodeKind(NodeKind::Iri | NodeKind::BNode | NodeKind::NonLiteral)
            ) {
                facets.append(&mut numeric_facets);
            }
            if !facets.is_empty() {
                *nc = nc.clone().with_xsfacets(facets);
            }
        }
        exprs.push(expr);
    }
    // The ShExC grammar does not have node constraints with only facets of both kinds
    let others = [string_facets, numeric_facets].into_iter();
    for facets in others.chain(patterns.map(|pattern| vec![pattern])) {
        if !facets.is_empty() {
            exprs.push(ShapeExpr::node_constraint(NodeConstraint::new().with_xsfacets(facets)));
        }
    }
    if not_blank_node {
        // In ShEx, the label of a blank node can satisfy the facet
        exprs.push(ShapeExpr::shape_not(to_node_kind(NodeKind::BNode)));
    }
    Ok(exprs)
}

fn excludes_blank_nodes(conjuncts: &[&ValueConstraint]) -> Result<bool> {
    if conjuncts.contains(&&ValueConstraint::NodeKind(NodeKind::BNode)) {
        return Err(CoShaMoError::not_implemented(FACETS_ON_BLANK_NODES));
    }
    Ok(conjuncts.iter().any(|conjunct| {
        matches!(
            conjunct,
            ValueConstraint::Datatype(_)
                | ValueConstraint::Values(_)
                | ValueConstraint::Stem(_)
                | ValueConstraint::Language(_)
                | ValueConstraint::Direction(_)
                | ValueConstraint::TripleTerm(_)
                | ValueConstraint::NodeKind(
                    NodeKind::Iri | NodeKind::Literal | NodeKind::IriOrLiteral | NodeKind::TripleTerm
                )
        )
    }))
}

fn to_xs_facet(facet: &Facet) -> Result<XsFacet> {
    let number = |bound: &Bound| {
        bound.number().ok_or_else(|| {
            CoShaMoError::not_implemented(format!("ShEx facets that are not numbers, such as {}", bound.literal()))
        })
    };
    Ok(match facet {
        Facet::MinLength(n) => XsFacet::min_length(*n as usize),
        Facet::MaxLength(n) => XsFacet::max_length(*n as usize),
        Facet::Pattern(pattern) => match pattern.flags() {
            Some(flags) => XsFacet::pattern_flags(pattern.regex(), flags),
            None => XsFacet::pattern(pattern.regex()),
        },
        Facet::MinInclusive(bound) => XsFacet::min_inclusive(number(bound)?),
        Facet::MinExclusive(bound) => XsFacet::min_exclusive(number(bound)?),
        Facet::MaxInclusive(bound) => XsFacet::max_inclusive(number(bound)?),
        Facet::MaxExclusive(bound) => XsFacet::max_exclusive(number(bound)?),
        Facet::TotalDigits(n) => XsFacet::totaldigits(*n as usize),
        Facet::FractionDigits(n) => XsFacet::fractiondigits(*n as usize),
    })
}

fn to_shape_expr(value: &ValueConstraint, coshamo: &CoShaMo) -> Result<ShapeExpr> {
    if let Some(values) = to_value_set(value) {
        return Ok(ShapeExpr::node_constraint(NodeConstraint::new().with_values(values)));
    }
    let convert_all = |constraints: &OrderedSet<ValueConstraint>| {
        let exprs = constraints.iter().map(|constraint| to_shape_expr(constraint, coshamo));
        exprs.collect::<Result<Vec<_>>>()
    };
    Ok(match value {
        ValueConstraint::Any => ShapeExpr::empty_shape(),
        ValueConstraint::Datatype(datatype) => {
            ShapeExpr::node_constraint(NodeConstraint::new().with_datatype(IriRef::iri(datatype.clone())))
        },
        ValueConstraint::NodeKind(node_kind) => to_node_kind(*node_kind),
        // Without EXTRA, an instance of the class could not have other types
        ValueConstraint::Class(class) => ShapeExpr::shape(shex_ast::Shape::new(
            None,
            Some(vec![IriRef::iri(IriS::rdf_type())]),
            Some(type_constraint(&OrderedSet::from([class.clone()]))),
        )),
        ValueConstraint::Ref(label) => ShapeExpr::shape_ref(label.into()),
        ValueConstraint::Facet(_)
        | ValueConstraint::Values(_)
        | ValueConstraint::Stem(_)
        | ValueConstraint::Language(_)
        | ValueConstraint::Direction(_) => single_or(to_shape_exprs(&[value], coshamo)?, ShapeExpr::and),
        ValueConstraint::And(_) => single_or(to_shape_exprs(&value.conjuncts(), coshamo)?, ShapeExpr::and),
        ValueConstraint::Or(constraints) => single_or(convert_all(constraints)?, ShapeExpr::or),
        ValueConstraint::Not(constraint) => ShapeExpr::shape_not(to_shape_expr(constraint, coshamo)?),
        ValueConstraint::Shape(shape) => CoShaMo2ShEx::default().convert_shape(shape, true, coshamo)?,
        ValueConstraint::TripleTerm(triple_term) => to_triple_term(triple_term, coshamo)?,
    })
}

fn to_triple_term(triple_term: &TripleTerm, coshamo: &CoShaMo) -> Result<ShapeExpr> {
    let part = |constraint: &ValueConstraint| match constraint {
        ValueConstraint::Any => Ok(None),
        constraint => to_shape_expr(constraint, coshamo).map(Some),
    };
    let predicate = match &triple_term.predicate {
        ValueConstraint::Any => None,
        predicate => {
            let values = to_value_set(predicate).ok_or_else(|| {
                CoShaMoError::not_implemented(format!(
                    "a predicate of a ShEx triple term with a constraint that is not a value set: {predicate}"
                ))
            })?;
            Some(match values.as_slice() {
                [ValueSetValue::ObjectValue(ObjectValue::IriRef(iri))] => TripleTermPredicate::IriRef(iri.clone()),
                _ => TripleTermPredicate::Values(NodeConstraint::new().with_values(values)),
            })
        },
    };
    let ttc = TripleTermConstraint::new(part(&triple_term.subject)?, predicate, part(&triple_term.object)?);
    Ok(ShapeExpr::triple_term(ttc.with_asserted(triple_term.asserted)))
}

/// `extra` has the paths of `EXTRA`, for the asserted triples and for the others.
fn to_shape(closed: Option<bool>, extra: BTreeSet<Path>, triple_expr: Option<shex_ast::TripleExpr>) -> shex_ast::Shape {
    let (mut asserted, mut non_asserted) = (Vec::new(), Vec::new());
    for path in extra {
        match path {
            Path::Predicate(predicate) => asserted.push(IriRef::iri(predicate)),
            Path::NonAsserted(NonAsserted::Predicate(predicate)) => non_asserted.push(IriRef::iri(predicate)),
            _ => {},
        }
    }
    let non_empty = |predicates: Vec<IriRef>| (!predicates.is_empty()).then_some(predicates);
    shex_ast::Shape::new(closed, non_empty(asserted), triple_expr).with_extra_non_asserted(non_empty(non_asserted))
}

fn to_triple_expr(expression: &TripleExpr, coshamo: &CoShaMo) -> Result<shex_ast::TripleExpr> {
    let (members, cardinality) = match expression {
        TripleExpr::Property(path, property) => return to_triple_constraint(path, property, coshamo),
        TripleExpr::EachOf(members, cardinality) | TripleExpr::OneOf(members, cardinality) => (members, *cardinality),
    };
    let members = members.iter().map(|e| Ok(to_triple_expr(e, coshamo)?.into()));
    let expressions = members.collect::<Result<Vec<_>>>()?;
    let (min, max) = to_min_max(cardinality)?;
    Ok(match expression {
        TripleExpr::OneOf(..) => shex_ast::TripleExpr::OneOf {
            id: None,
            expressions,
            min,
            max,
            sem_acts: None,
            annotations: None,
        },
        _ => shex_ast::TripleExpr::EachOf {
            id: None,
            expressions,
            min,
            max,
            sem_acts: None,
            annotations: None,
        },
    })
}

fn to_triple_constraint(path: &Path, property: &Property, coshamo: &CoShaMo) -> Result<shex_ast::TripleExpr> {
    let to_optional = |value: &ValueConstraint| match value {
        ValueConstraint::Any => Ok(None),
        value => to_shape_expr(value, coshamo).map(Some),
    };
    let value_expr = to_optional(property.value())?;
    let (min, max) = to_min_max(property.cardinality())?;
    let blocks = property.reifiers().ok_or_else(|| {
        CoShaMoError::not_implemented(format!("the constraint {} on a triple in ShEx", property.triple()))
    })?;
    let blocks = blocks.iter().map(|block| {
        let (min, max) = to_min_max(block.cardinality)?;
        let reifier = to_optional(&block.reifier)?;
        Ok(ReifierConstraint::new(reifier).with_min(min).with_max(max))
    });
    let blocks = blocks.collect::<Result<Vec<_>>>()?;
    let triple_constraint = |predicate: &IriS, inverse: bool| {
        let predicate = IriRef::iri(predicate.clone());
        shex_ast::TripleExpr::triple_constraint(None, inverse.then_some(true), predicate, value_expr.clone(), min, max)
    };
    let constraint = match path {
        Path::Predicate(predicate) => triple_constraint(predicate, false),
        Path::Inverse(predicate) => triple_constraint(predicate, true),
        Path::NonAsserted(NonAsserted::Predicate(predicate)) => {
            triple_constraint(predicate, false).with_non_asserted(Some(true))
        },
        Path::NonAsserted(NonAsserted::Inverse(predicate)) => {
            triple_constraint(predicate, true).with_non_asserted(Some(true))
        },
        Path::NonAsserted(NonAsserted::Except(_)) => shex_ast::TripleExpr::non_asserted_wildcard(value_expr, min, max),
        _ => {
            return Err(CoShaMoError::not_implemented(format!(
                "the property path {path} in ShEx"
            )));
        },
    };
    Ok(constraint
        .with_reifiers((!blocks.is_empty()).then_some(blocks))
        .with_annotations(to_annotations(property.annotations())))
}

fn to_min_max(cardinality: Cardinality) -> Result<(Option<i32>, Option<i32>)> {
    if cardinality == Cardinality::ONE {
        return Ok((None, None));
    }
    let bound = |n: u32| {
        i32::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
            cardinality: cardinality.to_string(),
        })
    };
    let max = cardinality.max().map(bound).transpose()?.unwrap_or(UNBOUNDED);
    Ok((Some(bound(cardinality.min())?), Some(max)))
}

/// The maximum cardinality of `*` and `+` in the ShEx abstract syntax.
const UNBOUNDED: i32 = -1;

fn convert_cardinality(min: Option<i32>, max: Option<i32>) -> Result<Cardinality> {
    let (min, max) = (min.unwrap_or(1), max.unwrap_or(1));
    let bound = |n: i32| {
        u32::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
            cardinality: format!("{{{min},{max}}}"),
        })
    };
    let max = if max == UNBOUNDED { None } else { Some(bound(max)?) };
    Ok(Cardinality::new(bound(min)?, max))
}

fn convert_label(label: &ShapeExprLabel, prefixmap: &PrefixMap) -> Result<ShapeLabel> {
    match label {
        ShapeExprLabel::IriRef { value } => Ok(ShapeLabel::Iri(resolve(value, prefixmap)?)),
        ShapeExprLabel::BNode { value } => Ok(ShapeLabel::BNode(value.value().to_owned())),
        ShapeExprLabel::Start => Err(CoShaMoError::not_implemented("ShEx references to START")),
    }
}

fn resolve(iri_ref: &IriRef, prefixmap: &PrefixMap) -> Result<IriS> {
    prefixmap
        .resolve_iriref(iri_ref.clone())
        .map_err(|e| CoShaMoError::UnresolvedName {
            name: iri_ref.to_string(),
            error: e.to_string(),
        })
}

fn is_not_empty<T>(items: &Option<Vec<T>>) -> bool {
    items.as_ref().is_some_and(|items| !items.is_empty())
}

impl From<&ShapeLabel> for ShapeExprLabel {
    fn from(label: &ShapeLabel) -> Self {
        match label {
            ShapeLabel::Iri(iri) => ShapeExprLabel::iri(iri.clone()),
            ShapeLabel::BNode(id) => ShapeExprLabel::bnode(BNode::new(id)),
        }
    }
}

impl From<shex_ast::NodeKind> for NodeKind {
    fn from(node_kind: shex_ast::NodeKind) -> Self {
        match node_kind {
            shex_ast::NodeKind::Iri => NodeKind::Iri,
            shex_ast::NodeKind::BNode => NodeKind::BNode,
            shex_ast::NodeKind::Literal => NodeKind::Literal,
            shex_ast::NodeKind::NonLiteral => NodeKind::NonLiteral,
        }
    }
}

fn to_node_kind(node_kind: NodeKind) -> ShapeExpr {
    let shex = |node_kind| ShapeExpr::node_constraint(NodeConstraint::new().with_node_kind(node_kind));
    match node_kind {
        NodeKind::Iri => shex(shex_ast::NodeKind::Iri),
        NodeKind::BNode => shex(shex_ast::NodeKind::BNode),
        NodeKind::Literal => shex(shex_ast::NodeKind::Literal),
        NodeKind::NonLiteral => shex(shex_ast::NodeKind::NonLiteral),
        NodeKind::TripleTerm => ShapeExpr::triple_term(TripleTermConstraint::default()),
        NodeKind::BNodeOrLiteral => ShapeExpr::or(vec![to_node_kind(NodeKind::BNode), to_node_kind(NodeKind::Literal)]),
        NodeKind::IriOrLiteral => ShapeExpr::or(vec![to_node_kind(NodeKind::Iri), to_node_kind(NodeKind::Literal)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shex_ast::ShExParser;

    const PREFIXES: &str = "PREFIX : <http://example.org/>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n";

    fn convert(options: ConversionOptions, shex: &str) -> Result<CoShaMo> {
        let source = IriS::new_unchecked("http://example.org/schema");
        let schema =
            ShExParser::parse(&format!("{PREFIXES}{shex}"), None, &source).unwrap_or_else(|e| panic!("{shex}: {e}"));
        ShEx2CoShaMo::new(options).convert(&schema)
    }

    /// Each schema has one feature that the model cannot represent.
    const SKIPPABLE: [(&str, &str); 5] = [
        (":S EXTRA NONASSERTED :p { NONASSERTED . IRI }", "EXTRA"),
        ("ABSTRACT :S { :p . }", "ABSTRACT"),
        (":S { :p . ; ( :q . | :r . ) // :a 1 }", "annotations"),
        (":S { :p . %:act{ x %} }", "semantic actions"),
        (":S { :p . } %:act{ x %}", "semantic actions"),
    ];

    /// These features hide a property or a value constraint.
    const NOT_SKIPPABLE: [(&str, &str); 2] = [
        (":S { :p BNODE /x/ }", "string facets on blank nodes"),
        (":S EXTERNAL", "EXTERNAL"),
    ];

    fn round_trip(coshamo: &CoShaMo) -> CoShaMo {
        let shex = coshamo2shex(coshamo).unwrap_or_else(|e| panic!("{}: {e}", coshamo.to_yaml()));
        ShEx2CoShaMo::default().convert(&shex).unwrap()
    }

    /// The YAML of the model, which must be the same after a conversion to ShEx and back.
    fn stable_yaml(shex: &str) -> String {
        let coshamo = convert(ConversionOptions::new(), shex).unwrap_or_else(|e| panic!("{shex}: {e}"));
        let yaml = coshamo.to_yaml();
        assert_eq!(round_trip(&coshamo).to_yaml(), yaml, "{shex}");
        assert_eq!(CoShaMo::from_yaml(&yaml).unwrap().shapes(), coshamo.shapes(), "{yaml}");
        yaml
    }

    #[test]
    fn extra_is_about_the_value_and_the_reifiers() {
        let yaml = stable_yaml(":S EXTRA :p { :p IRI {| :q . |} }");
        assert!(yaml.contains("triple: { not: {"), "{yaml}");
        assert!(yaml.contains("tripleTerm: { object: { nodeKind: IRI } }"), "{yaml}");
        // Every value matches, and the triples without the block are extra
        let yaml = stable_yaml(":S EXTRA NONASSERTED :p { NONASSERTED :p . {| :q . |} + }");
        assert!(!yaml.contains("tripleTerm"), "{yaml}");
    }

    #[test]
    fn languages_can_have_a_direction() {
        for range in [
            "@ar--rtl",
            "@ar--rtl~",
            "@ar~ - @ar--rtl - @ar-EG--ltr~",
            "@--rtl - @ar",
            "@en~ - @--rtl",
        ] {
            stable_yaml(&format!(":S {{ :p [ {range} ] }}"));
        }
    }

    /// The wildcard of ShEx depends on the shape, but the one of the model does not.
    #[test]
    fn the_wildcard_keeps_its_meaning() {
        let convert_shape = |shape: &str| {
            let yaml = format!("prefixes: {{ ex: http://e.org/ }}\nshapes: {{ ex:S: {shape} }}");
            let coshamo = CoShaMo::from_yaml(&yaml).unwrap();
            coshamo2shex(&coshamo).map(|_| round_trip(&coshamo).to_yaml())
        };
        for (shape, parts) in [
            // The shape must mention ex:p
            (
                "{ properties: { nonAsserted !(ex:p): { card: 1 } } }",
                vec!["nonAsserted ex:p: { card: 0..* }", "nonAsserted !(ex:p)"],
            ),
            (
                "{ closed: nonAsserted, properties: { nonAsserted !(ex:p): { card: 1 } } }",
                vec!["closed: nonAsserted", "nonAsserted ex:p: { card: 0 }"],
            ),
            // Two shapes, because the wildcard also matches ex:p
            (
                "{ properties: { nonAsserted ex:p: { nodeKind: IRI }, nonAsserted !(): { card: 0..3 } } }",
                vec![
                    "nonAsserted ex:p: { nodeKind: IRI }",
                    "\"nonAsserted !()\": { card: 0..3 }",
                ],
            ),
        ] {
            let yaml = convert_shape(shape).unwrap();
            assert!(parts.iter().all(|part| yaml.contains(part)), "{shape}: {yaml}");
        }
        for shape in [
            "{ expressions: [{ eachOf: [{ nonAsserted ex:p: {} }, { nonAsserted !(): {} }] }] }",
            "{ closed: nonAsserted, properties: { nonAsserted ex:p: {}, nonAsserted !(): { card: 0..3 } } }",
        ] {
            assert!(convert_shape(shape).is_err(), "{shape}");
        }
        let extended = ":S { NONASSERTED . . } :T EXTENDS @:S { NONASSERTED :p . }";
        let error = convert(ConversionOptions::new(), extended).unwrap_err().to_string();
        assert!(error.contains("NONASSERTED"), "{error}");
    }

    /// One triple constraint of ShEx has one list of blocks.
    #[test]
    fn several_lists_of_blocks_are_several_shapes() {
        let yaml =
            "prefixes: { ex: http://e.org/ }\nshapes: { ex:S: { properties: { ex:p: { and: [], card: 0..2, triple: \
                    { shape: [{ properties: { ^rdf:reifies: { card: 1 } } }, { expressions: \
                    [{ oneOf: [{ ^rdf:reifies: {} }, { ^ex:q: {} }] }] }] } } } } }"
                .replace(
                    "{ ex: http://e.org/ }",
                    "{ ex: http://e.org/, rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns# }",
                );
        let obstacles = CoShaMo::from_yaml(&yaml).unwrap().shex_obstacles();
        assert_eq!(obstacles.len(), 1, "{obstacles:?}");

        let both = ":S { :p . {| :a . |} {| :b . |} } AND { :p . {| :c . |} {| :d . |} }";
        let coshamo = convert(ConversionOptions::new(), both).unwrap();
        assert!(coshamo.to_yaml().contains("triple: {"), "{}", coshamo.to_yaml());
        assert_eq!(round_trip(&coshamo).shapes(), coshamo.shapes());
    }

    #[test]
    fn unsupported_features_are_errors() {
        for (shex, feature) in SKIPPABLE.into_iter().chain(NOT_SKIPPABLE) {
            let error = convert(ConversionOptions::new(), shex)
                .expect_err(&format!("{shex} should be an error"))
                .to_string();
            assert!(error.contains(feature), "{shex}: {error}");
        }
    }

    #[test]
    fn lossy_conversion_skips_only_some_features() {
        let options = ConversionOptions::new().with_lossy(true);
        for (shex, _) in SKIPPABLE {
            let coshamo = convert(options, shex).unwrap_or_else(|e| panic!("{shex}: {e}"));
            let shape = coshamo.shapes().last().unwrap().1;
            assert!(!shape.properties().is_empty(), "{shex}");
        }
        for (shex, _) in NOT_SKIPPABLE {
            assert!(convert(options, shex).is_err(), "{shex} should be an error");
            let options = ConversionOptions::new().with_outline(true);
            let coshamo = convert(options, shex).unwrap_or_else(|e| panic!("{shex}: {e}"));
            assert_eq!(coshamo.shapes().len(), 1, "{shex}");
        }
    }

    #[test]
    fn the_start_shape_is_a_constraint() {
        for (start, expected) in [
            ("", None),
            ("start = @:S", Some("@http://example.org/S")),
            (
                "start = @:S AND NOT @:T",
                Some("@http://example.org/S AND NOT @http://example.org/T"),
            ),
            ("start = { :q . }", Some("{ http://example.org/q _ 1 }")),
        ] {
            let coshamo = convert(
                ConversionOptions::new(),
                &format!("{start}\n:S {{ :p . }} :T {{ :q . }}"),
            )
            .unwrap();
            assert_eq!(coshamo.start().map(ToString::to_string).as_deref(), expected);
            assert_eq!(coshamo.shapes().len(), 2, "{start}");
            let written = coshamo2shex(&coshamo).unwrap();
            assert_eq!(
                ShEx2CoShaMo::default().convert(&written).unwrap().start(),
                coshamo.start()
            );
        }
    }

    #[test]
    fn the_model_remembers_the_shapes_of_a_conjunction() {
        let parts = |shex: &str| {
            let coshamo = convert(ConversionOptions::new(), &format!("{shex} :T {{ }}")).unwrap();
            let yaml = CoShaMo::from_yaml(&coshamo.to_yaml()).unwrap();
            assert_eq!(coshamo.shapes(), yaml.shapes(), "{shex}");
            coshamo.shapes()[0].conjuncts().len()
        };
        for (shex, expected) in [
            (":S { :p . ; :q . }", 1),
            (":S @:T AND { :p . ; :q . }", 1),
            (":S @:T AND { :p . } AND { :q . }", 2),
            (":S { :p . } AND { :p IRI } AND { :q . }", 3),
            (":S { :p . } AND { :p . }", 1),
            // Without EXTENDS or CLOSED, the shapes join in one
            (":S EXTENDS @:T { :p . } AND { :q . }", 1),
        ] {
            assert_eq!(parts(shex), expected, "{shex}");
        }
        let source = "{ shapes: { <http://e.org/S>: { and: \
            [{ shape: { properties: { <http://e.org/p>: {} } } }, { shape: { properties: { <http://e.org/q>: {} } } }] } } }";
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        assert_eq!(coshamo.shapes()[0].conjuncts().len(), 2);
        let mut shape = coshamo.shapes()[0].clone();
        shape.add_property(IriS::new_unchecked("http://e.org/r"), Property::default());
        assert_eq!(shape.conjuncts().len(), 1);
    }

    #[test]
    fn an_obstacle_can_be_in_the_start_shape() {
        let source = "{ start: { properties: { <http://e.org/p>/<http://e.org/q>: {} } }, shapes: {} }";
        let error = coshamo2shex(&CoShaMo::from_yaml(source).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("_:start has the property path"), "{error}");
    }

    #[test]
    fn the_model_says_what_shex_does_not_have() {
        let source = "
prefixes: { ex: http://example.org/ }
shapes:
  ex:S:
    properties:
      ex:p: { equals: ex:q, uniqueLang: true, shape: { properties: { ex:a/ex:b*: {} } } }
      ^ex:r: {}
  ex:T: { properties: { ex:p: {} } }
";
        let coshamo = CoShaMo::from_yaml(source).unwrap();
        let obstacles: Vec<_> = coshamo.shex_obstacles().iter().map(ToString::to_string).collect();
        let shape = "http://example.org/S has the";
        assert_eq!(
            obstacles,
            [
                format!(
                    "{shape} constraint equals(http://example.org/q) on http://example.org/p, which is not supported in ShEx yet"
                ),
                format!("{shape} constraint uniqueLang on http://example.org/p, which is not supported in ShEx yet"),
                format!(
                    "{shape} property path <http://example.org/a>/<http://example.org/b>*, which is not supported in ShEx yet"
                ),
            ]
        );
        let error = coshamo2shex(&coshamo).unwrap_err().to_string();
        assert!(obstacles.iter().all(|obstacle| error.contains(obstacle)), "{error}");
    }

    #[test]
    fn references_to_triple_expressions_are_included() {
        let options = ConversionOptions::new();
        let included = ":S { :p { $:e ( :q IRI ; &:f ) } } :T { ( &:e ; :s . ) {2} ; $:f :r . }";
        let expected = ":S { :p { :q IRI ; :r . } } :T { ( :q IRI ; :r . ; :s . ) {2} ; :r . }";
        let yaml = |shex| convert(options, shex).unwrap().to_yaml();
        assert_eq!(yaml(included), yaml(expected));
        for shex in [
            ":S { &:unknown }",
            ":S { $:e ( :p . ; &:e ) }",
            ":S { $:e &:f } :T { $:f &:e }",
        ] {
            // The parser rejects some of them
            let source = IriS::new_unchecked("http://example.org/schema");
            if let Ok(schema) = ShExParser::parse(&format!("{PREFIXES}{shex}"), None, &source) {
                let error = ShEx2CoShaMo::new(options).convert(&schema).unwrap_err().to_string();
                assert!(error.contains("references (&)"), "{shex}: {error}");
            }
        }
    }

    #[test]
    fn conformance_only_skips_what_does_not_change_the_conformance() {
        let options = ConversionOptions::new().with_conformance_only(true);
        for (shex, feature) in SKIPPABLE {
            let skipped = feature == "annotations";
            assert_eq!(convert(options, shex).is_ok(), skipped, "{shex}");
        }
    }

    fn with_target_classes(shape: &str) -> Result<String> {
        let coshamo = CoShaMo::from_yaml(&format!(
            "prefixes: {{ ex: http://e.org/, rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns# }}\n\
             shapes: {{ ex:S: {{ {shape} }} }}"
        ))?;
        let schema = CoShaMo2ShEx::new()
            .with_target_class_constraints(true)
            .convert(&coshamo)?;
        assert_ne!(schema.to_string(), coshamo2shex(&coshamo)?.to_string());
        Ok(schema.to_string())
    }

    #[test]
    fn target_classes_can_be_constraints() {
        let schema = with_target_classes("targetClass: [ex:C, ex:D]").unwrap();
        assert!(schema.contains("\"extra\""), "{schema}");
        assert!(
            schema.contains("\"min\": 1") && schema.contains("\"max\": -1"),
            "{schema}"
        );
        // The constraint on rdf:type matches the other types
        let schema = with_target_classes("targetClass: ex:C, properties: { rdf:type: { card: 0..* } }").unwrap();
        assert!(!schema.contains("\"extra\""), "{schema}");
        let error = with_target_classes("targetClass: ex:C, properties: { rdf:type: { nodeKind: IRI } }").unwrap_err();
        assert!(error.to_string().contains("rdf:type"), "{error}");
    }

    #[test]
    fn value_constraints_can_be_ignored() {
        let options = ConversionOptions::new().with_ignore_value_constraints(true);
        let coshamo = convert(options, ":S { :p [ 1 2 ] ; :q xsd:string }").unwrap();
        let shape = coshamo.shapes().first().unwrap().1;
        assert_eq!(shape.properties().len(), 2);
        assert!(shape.properties().values().all(|p| *p.value() == ValueConstraint::Any));
    }

    fn assert_converts_to(shex: &str, shape: &str) {
        let coshamo = convert(ConversionOptions::new(), shex).unwrap_or_else(|e| panic!("{shex}: {e}"));
        let expected = CoShaMo::from_yaml(&format!(
            "prefixes: {{ ex: http://example.org/, rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns# }}\n\
             shapes: {{ ex:S: {{ {shape} }} }}"
        ))
        .unwrap();
        assert_eq!(coshamo.shapes(), expected.shapes(), "{shex}: {}", coshamo.to_yaml());
        let again = ShEx2CoShaMo::default()
            .convert(&coshamo2shex(&coshamo).unwrap())
            .unwrap();
        assert_eq!(again.shapes(), coshamo.shapes(), "{shex}");
    }

    #[test]
    fn shape_expressions_can_be_shapes() {
        for (shex, shape) in [
            (":S IRI", "nodeKind: IRI"),
            (":S @:S", "shape: ex:S"),
            (":S { }", ""),
            (":S EXTRA a { a [ :C ] }", "class: ex:C"),
            (
                ":S { :p { :q . } }",
                "properties: { ex:p: { shape: { properties: { ex:q: {} } } } }",
            ),
            (
                ":S { :p { a [ :C ] } }",
                "properties: { ex:p: { shape: { properties: { rdf:type: { values: ex:C } } } } }",
            ),
            (":S { :p { } }", "properties: { ex:p: {} }"),
            (":S NOT (NOT IRI)", "nodeKind: IRI"),
            (
                ":S IRI AND CLOSED { :p . } AND { :p IRI + }",
                "nodeKind: IRI, closed: true, properties: { ex:p: {} }, \
                 shape: { properties: { ex:p: { nodeKind: IRI, card: 1..* } } }",
            ),
        ] {
            assert_converts_to(shex, shape);
        }
    }

    #[test]
    fn triple_expressions_are_additive_and_shapes_are_conjunctive() {
        let repeated = "{ eachOf: [{ ex:p: { nodeKind: IRI } }, { ex:p: { nodeKind: Literal } }] }";
        for (shex, shape) in [
            (":S { :p IRI ; :p LITERAL }", format!("expressions: [{repeated}]")),
            (
                ":S { :p IRI } AND { :p LITERAL }",
                "properties: { ex:p: { nodeKind: [IRI, Literal] } }".to_owned(),
            ),
            (
                ":S { :p IRI ; :p LITERAL } AND { :p . + ; :q . }",
                format!("properties: {{ ex:p: {{ card: 1..* }}, ex:q: {{}} }}, expressions: [{repeated}]"),
            ),
            (
                ":S { :p . ; :p . ? }",
                "properties: { ex:p: { card: 1..2 } }".to_owned(),
            ),
            (
                ":S { :p . | :q . ; :r . }",
                "expressions: [{ oneOf: [{ ex:p: {} }, { ex:q: {}, ex:r: {} }] }]".to_owned(),
            ),
            (
                ":S CLOSED { (:p . ; :q .){2,} ; :r . ? }",
                "closed: true, properties: { ex:r: { card: 0..1 } }, expressions: [{ ex:p: {}, ex:q: {}, card: 2..* }]"
                    .to_owned(),
            ),
            (
                ":S { :p { :q . | :r . } }",
                "properties: { ex:p: { shape: { expressions: [{ oneOf: [{ ex:q: {} }, { ex:r: {} }] }] } } }"
                    .to_owned(),
            ),
        ] {
            assert_converts_to(shex, &shape);
        }
    }

    #[test]
    fn extra_accepts_the_values_that_no_constraint_matches() {
        for (shex, shape) in [
            (
                ":S EXTRA :p { :p IRI {0} ; :q IRI }",
                "properties: { ex:q: { nodeKind: IRI } },
                 expressions: [{ eachOf: [{ ex:p: { nodeKind: IRI, card: 0 } }, { ex:p: { not: { nodeKind: IRI }, card: 0..* } }] }]",
            ),
            (
                ":S EXTRA :p { ^:p IRI }",
                "properties: { ^ex:p: { nodeKind: IRI } }",
            ),
            // EXTRA needs a constraint on the predicate
            (":S CLOSED EXTRA :p { :q . }", "closed: true, properties: { ex:q: {} }"),
            (
                ":S EXTRA a { a [ :C ] ; :q . }",
                "properties: { ex:q: {} }, expressions: [{ eachOf: [
                   { <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>: { values: [ex:C] } },
                   { <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>: { not: { values: [ex:C] }, card: 0..* } }] }]",
            ),
        ] {
            assert_converts_to(shex, shape);
        }
    }

    #[test]
    fn inverse_paths_have_no_extra() {
        let coshamo = convert(ConversionOptions::new(), ":S { ^:p IRI ; ^:p NOT IRI * }").unwrap();
        let schema = coshamo2shex(&coshamo).unwrap();
        assert!(!schema.to_string().contains("\"extra\""), "{schema}");
        assert_eq!(
            ShEx2CoShaMo::default().convert(&schema).unwrap().shapes(),
            coshamo.shapes()
        );
    }

    #[test]
    fn extra_is_written_back() {
        for shape in [
            ":S EXTRA :p { :p IRI }",
            ":S EXTRA :p { :p IRI + }",
            ":S CLOSED EXTRA :p EXTRA :q { :p IRI ; :q IRI ; :r . }",
            ":S EXTRA :p { (:p IRI | :q .) ; :p LITERAL + }",
            ":S EXTRA :p { ^:p IRI ; :p IRI }",
            ":S EXTRA :p { :p . {2} } AND EXTRA :p { :p IRI }",
        ] {
            let coshamo = convert(ConversionOptions::new(), shape).unwrap();
            let schema = coshamo2shex(&coshamo).unwrap();
            assert!(!schema.to_string().contains("ShapeNot"), "{schema}");
            let again = ShEx2CoShaMo::default().convert(&schema).unwrap();
            assert_eq!(again.shapes(), coshamo.shapes(), "{shape}: {schema}");
        }
    }

    #[test]
    fn a_closed_shape_accepts_the_predicates_of_its_expressions() {
        let shexc = to_shexc(
            "closed: true, properties: { ex:p: {} }, \
             expressions: [{ oneOf: [{ ex:p: {} }, { ex:q: {} }] }, { ex:p: {}, ex:r: {}, card: 0..* }]",
        )
        .unwrap();
        assert!(shexc.contains("ex:q . *") && shexc.contains("ex:r . *"), "{shexc}");
    }

    #[test]
    fn facets_have_a_simplest_form() {
        for (shex, shape) in [
            (":S LENGTH 5 /a\\/b/", "length: 5, pattern: a/b"),
            (":S /x/ AND NOT BNODE", "pattern: x"),
            (
                ":S MININCLUSIVE 05.50 MAXEXCLUSIVE 1E1",
                "minInclusive: 5.5, maxExclusive: 10",
            ),
            (
                ":S LITERAL TOTALDIGITS 5 FRACTIONDIGITS 2",
                "nodeKind: Literal, totalDigits: 5, fractionDigits: 2",
            ),
            (
                ":S LITERAL MINLENGTH 2 AND MINLENGTH 3 /x/ AND MININCLUSIVE 4 AND MININCLUSIVE 4.5",
                "nodeKind: Literal, minLength: 3, pattern: x, minInclusive: 4.5",
            ),
            (
                ":S NOT (/x/i AND /y/ AND @:S)",
                "not: { pattern: [{ regex: x, flags: i }, y], shape: ex:S }",
            ),
        ] {
            assert_converts_to(shex, shape);
        }
    }

    fn to_shexc(shape: &str) -> Result<String> {
        let coshamo = CoShaMo::from_yaml(&format!(
            "prefixes: {{ ex: http://e.org/ }}\nshapes: {{ ex:S: {{ {shape} }} }}"
        ))?;
        let formatter = shex_ast::ShExFormatter::default().without_colors();
        Ok(formatter.format_schema(&coshamo2shex(&coshamo)?))
    }

    #[test]
    fn facets_are_in_the_node_constraint_that_accepts_them() {
        for (shape, expected) in [
            (
                "datatype: ex:d, length: 5, minInclusive: 1",
                "ex:d LENGTH 5 MININCLUSIVE 1",
            ),
            (
                "nodeKind: IRI, minInclusive: 1, pattern: x",
                "IRI /x/ AND MININCLUSIVE 1",
            ),
            ("minInclusive: 1, pattern: x", "/x/ AND MININCLUSIVE 1 AND NOT BNODE"),
            ("datatype: ex:d, pattern: [x, y]", "ex:d /x/ AND /y/"),
            (
                "nodeKind: IRIOrLiteral, minLength: 2",
                "(IRI OR LITERAL) AND MINLENGTH 2",
            ),
        ] {
            let shexc = to_shexc(shape).unwrap();
            assert!(
                shexc
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .contains(expected),
                "{shape}: {shexc}"
            );
        }
        let error = to_shexc("minInclusive: '\"2020\"^^ex:d'").unwrap_err().to_string();
        assert!(error.contains("not numbers"), "{error}");
        let error = to_shexc("nodeKind: BNode, minLength: 1").unwrap_err().to_string();
        assert!(error.contains("string facets on blank nodes"), "{error}");
    }

    #[test]
    fn a_lossy_conversion_does_not_hide_the_types() {
        let options = ConversionOptions::new().with_lossy(true);
        let coshamo = convert(options, ":S EXTRA a { a [ :C ] }").unwrap();
        let expression = coshamo.shapes()[0].expressions().first().unwrap();
        assert!(expression.paths().contains(&IriS::rdf_type().into()));
    }

    #[test]
    fn node_kinds_without_equivalent_in_shex_are_disjunctions() {
        for (node_kind, expected) in [("BNodeOrLiteral", "BNode"), ("IRIOrLiteral", "IRI")] {
            let yaml =
                |value: &str| format!("shapes: {{ _:s: {{ properties: {{ <http://e.org/p>: {{ {value} }} }} }} }}");
            let coshamo = CoShaMo::from_yaml(&yaml(&format!("nodeKind: {node_kind}"))).unwrap();
            let again = ShEx2CoShaMo::default()
                .convert(&coshamo2shex(&coshamo).unwrap())
                .unwrap();
            let expected = yaml(&format!("or: [{{ nodeKind: {expected} }}, {{ nodeKind: Literal }}]"));
            assert_eq!(again.shapes(), CoShaMo::from_yaml(&expected).unwrap().shapes());
        }
    }
}

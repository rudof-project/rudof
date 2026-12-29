//! Conversions between CoShaMo and ShEx.

use crate::TripleExpr;
use crate::facet::exact_length;
use crate::stem::{literals_with_text, text_of_literals};
use crate::{
    Annotations, Bound, Cardinality, CoShaMo, CoShaMoError, ConversionOptions, Facet, Literal, NodeKind, Obstacle,
    OrderedSet, Path, Pattern, Property, Shape, ShapeLabel, Stem, Value, ValueConstraint,
};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::Lang;
use rudof_rdf::rdf_core::vocabs::RdfVocab;
use shex_ast::ast::{IriRefOrWildcard, LangOrWildcard, StringOrWildcard};
use shex_ast::ast::{
    iri_exclusion::IriExclusion, language_exclusion::LanguageExclusion, literal_exclusion::LiteralExclusion,
};
use shex_ast::{
    Annotation, BNode, NodeConstraint, NumericFacet, ObjectValue, Schema, ShapeDecl, ShapeExpr, ShapeExprLabel,
    ShapeExprWrapper, StringFacet, ValueSetValue, XsFacet,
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
        for decl in &shapes {
            options.unsupported_if(decl.is_abstract, "ShEx ABSTRACT")?;
            coshamo.add_shape(
                convert_label(decl.id(), &prefixmap)?,
                self.convert_shape(&decl.shape_expr, &prefixmap)?,
            )?;
        }
        let start = schema.start().map(|start| self.convert_shape_expr(&start, &prefixmap));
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
        let mut shape_expr = shape_expr.clone();
        let annotations = convert_annotations(&take_annotations(&mut shape_expr), prefixmap)?;
        let shape = match &shape_expr {
            // As a class, the shape would hide the property rdf:type
            ShapeExpr::Shape(shape) if self.options.lossy() => self.convert_triple_constraints(shape, prefixmap)?,
            _ => self.convert_shape_expr(&shape_expr, prefixmap)?.into(),
        };
        Ok(shape.with_annotations(annotations))
    }

    fn convert_triple_constraints(&self, shape: &shex_ast::Shape, prefixmap: &PrefixMap) -> Result<Shape> {
        let options = &self.options;
        options.unsupported_if(is_not_empty(&shape.sem_acts), "ShEx semantic actions")?;
        options.unsupported_if(
            shape.is_closed_non_asserted() || is_not_empty(&shape.extra_non_asserted),
            "ShEx CLOSED or EXTRA for NONASSERTED triples",
        )?;
        options.unsupported_info_if(
            is_not_empty(&shape.annotations),
            "ShEx annotations of a shape without a label",
        )?;

        let extends = shape.extends.iter().flatten();
        let extends = extends.map(|label| convert_label(label, prefixmap));
        let mut result = Shape::new()
            .with_closed(shape.is_closed())
            .with_extends(extends.collect::<Result<Vec<_>>>()?);
        let mut expression = match shape.triple_expr() {
            Some(triple_expr) => self.convert_triple_expr(&triple_expr, prefixmap)?,
            None => TripleExpr::each_of([], Cardinality::ONE),
        };
        for extra in shape.extra.iter().flatten() {
            let predicate = Path::from(resolve(extra, prefixmap)?);
            // Without a constraint on the predicate, EXTRA has no effect
            if expression.paths().contains(&predicate) {
                expression = expression.with_extra(predicate);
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
            add_paths(triple_expr, prefixmap, &mut paths)?;
            result.sort_properties(&paths);
        }
        Ok(result)
    }

    fn convert_triple_expr(&self, triple_expr: &shex_ast::TripleExpr, prefixmap: &PrefixMap) -> Result<TripleExpr> {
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
                let expressions = expressions.iter().map(|e| self.convert_triple_expr(&e.te, prefixmap));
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
                let Some(predicate) = predicate.as_ref().filter(|_| *non_asserted != Some(true)) else {
                    options.unsupported("ShEx NONASSERTED triple constraints")?;
                    return Ok(TripleExpr::each_of([], Cardinality::ONE));
                };
                options.unsupported_if(is_not_empty(reifiers), "ShEx reifier constraints")?;
                options.unsupported_if(*negated == Some(true), "ShEx negated triple constraints")?;
                options.unsupported_if(is_not_empty(sem_acts), "ShEx semantic actions")?;
                let value = match value_expr {
                    Some(value_expr) if !options.ignore_value_constraints() => {
                        self.convert_shape_expr(value_expr, prefixmap)?
                    },
                    _ => ValueConstraint::Any,
                };
                let property = Property::new(value, convert_cardinality(*min, *max)?).with_annotations(
                    convert_annotations(annotations.as_deref().unwrap_or_default(), prefixmap)?,
                );
                Ok(TripleExpr::Property(
                    convert_path(predicate, *inverse, prefixmap)?,
                    property,
                ))
            },
            shex_ast::TripleExpr::Ref(_) => Err(CoShaMoError::not_implemented("ShEx triple expression references (&)")),
        }
    }

    fn convert_shape_expr(&self, shape_expr: &ShapeExpr, prefixmap: &PrefixMap) -> Result<ValueConstraint> {
        let convert_all = |shape_exprs: &[ShapeExprWrapper]| {
            let constraints = shape_exprs.iter().map(|e| self.convert_shape_expr(&e.se, prefixmap));
            constraints.collect::<Result<Vec<_>>>()
        };
        match shape_expr {
            ShapeExpr::Ref(label) => Ok(ValueConstraint::Ref(convert_label(label, prefixmap)?)),
            ShapeExpr::ShapeAnd { shape_exprs } => Ok(ValueConstraint::and_as_written(convert_all(shape_exprs)?)),
            ShapeExpr::ShapeOr { shape_exprs } => Ok(ValueConstraint::or(convert_all(shape_exprs)?)),
            ShapeExpr::ShapeNot { shape_expr } => Ok(self.convert_shape_expr(&shape_expr.se, prefixmap)?.negate()),
            ShapeExpr::Shape(shape) => match convert_class(shape, prefixmap)? {
                Some(class) => Ok(ValueConstraint::Class(class)),
                None => Ok(self.convert_triple_constraints(shape, prefixmap)?.into()),
            },
            ShapeExpr::TripleTermConstraint(_) => {
                self.options.unsupported_constraint("ShEx triple term constraints")?;
                Ok(ValueConstraint::Any)
            },
            ShapeExpr::External => {
                self.options.unsupported_constraint("ShEx EXTERNAL")?;
                Ok(ValueConstraint::Any)
            },
            ShapeExpr::NodeConstraint(nc) => {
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
                options
                    .unsupported_info_if(is_not_empty(&nc.annotations()), "ShEx annotations of a node constraint")?;
                Ok(value)
            },
        }
    }
}

fn convert_path(predicate: &IriRef, inverse: Option<bool>, prefixmap: &PrefixMap) -> Result<Path> {
    let predicate = resolve(predicate, prefixmap)?;
    Ok(match inverse {
        Some(true) => Path::Inverse(predicate),
        _ => Path::Predicate(predicate),
    })
}

/// The paths of an expression, in the order of the schema.
fn add_paths(triple_expr: &shex_ast::TripleExpr, prefixmap: &PrefixMap, paths: &mut Vec<Path>) -> Result<()> {
    match triple_expr {
        shex_ast::TripleExpr::EachOf { expressions, .. } | shex_ast::TripleExpr::OneOf { expressions, .. } => {
            expressions
                .iter()
                .try_for_each(|e| add_paths(&e.te, prefixmap, paths))?;
        },
        shex_ast::TripleExpr::TripleConstraint {
            predicate: Some(predicate),
            inverse,
            ..
        } => {
            paths.push(convert_path(predicate, *inverse, prefixmap)?);
        },
        shex_ast::TripleExpr::TripleConstraint { predicate: None, .. } | shex_ast::TripleExpr::Ref(_) => {},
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
        let value = match annotation.object() {
            ObjectValue::IriRef(iri) => Value::Iri(resolve(&iri, prefixmap)?),
            ObjectValue::Literal(literal) => Value::Literal(Literal::from_concrete(&literal, prefixmap)?),
            ObjectValue::TripleTerm(_) => {
                return Err(CoShaMoError::not_implemented("ShEx triple terms in annotations"));
            },
        };
        result.add(resolve(&annotation.predicate(), prefixmap)?, value);
    }
    Ok(result)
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
    let language_stem = |lang: &Lang| ValueConstraint::from(Stem::Language(lang.clone()));
    let mut values = OrderedSet::new();
    let mut values_position = None;
    let mut others = Vec::new();
    for value in value_set {
        others.push(match value {
            ValueSetValue::ObjectValue(ObjectValue::IriRef(iri)) => {
                values_position.get_or_insert(others.len());
                values.insert(Value::Iri(resolve(iri, prefixmap)?));
                continue;
            },
            ValueSetValue::ObjectValue(ObjectValue::Literal(literal)) => {
                values_position.get_or_insert(others.len());
                values.insert(Value::Literal(Literal::from_concrete(literal, prefixmap)?));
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
                base_direction: None,
            } => ValueConstraint::Language(language_tag.clone()),
            ValueSetValue::LanguageStem {
                stem,
                base_direction: None,
            } => language_or_wildcard(stem),
            ValueSetValue::LanguageStemRange {
                stem,
                base_direction: None,
                exclusions,
            } => {
                let excluded = exclusions.iter().flatten().map(|exclusion| match exclusion {
                    LanguageExclusion::Language {
                        language_tag,
                        base_direction: None,
                    } => Ok(ValueConstraint::Language(language_tag.clone())),
                    LanguageExclusion::LanguageStem {
                        stem: LangOrWildcard::Lang(stem),
                        base_direction: None,
                    } => Ok(language_stem(stem)),
                    _ => Err(CoShaMoError::not_implemented(
                        "ShEx language exclusions with a direction",
                    )),
                });
                let excluded = ValueConstraint::or(excluded.collect::<Result<Vec<_>>>()?);
                ValueConstraint::and([language_or_wildcard(stem), excluded.negate()])
            },
            ValueSetValue::Language { .. }
            | ValueSetValue::LanguageStem { .. }
            | ValueSetValue::LanguageStemRange { .. } => {
                return Err(CoShaMoError::not_implemented("ShEx languages with a base direction"));
            },
            ValueSetValue::ObjectValue(ObjectValue::TripleTerm(_)) => {
                return Err(CoShaMoError::not_implemented("ShEx triple terms in a value set"));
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
        ValueConstraint::Language(lang) => Some(vec![ValueSetValue::language(lang.clone())]),
        ValueConstraint::And(_) => {
            let conjuncts = constraint.conjuncts();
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

/// `ex:a~ - ex:a1 - ex:a2~`, if all the other constraints are exclusions.
fn to_range(stem: &Stem, others: &[&ValueConstraint]) -> Option<ValueSetValue> {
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
        Stem::Language(lang) => {
            let exclusions = excluded.into_iter().map(|constraint| match constraint {
                ValueConstraint::Stem(Stem::Language(stem)) => Some(LanguageExclusion::language_stem(stem.clone())),
                ValueConstraint::Language(lang) => Some(LanguageExclusion::language(lang.clone())),
                _ => None,
            });
            let exclusions = exclusions.collect::<Option<Vec<_>>>()?;
            if is_empty {
                ValueSetValue::language_stem(lang.clone())
            } else {
                ValueSetValue::LanguageStemRange {
                    stem: LangOrWildcard::Lang(lang.clone()),
                    base_direction: None,
                    exclusions: Some(exclusions),
                }
            }
        },
    })
}

fn language_or_wildcard(stem: &LangOrWildcard) -> ValueConstraint {
    match stem {
        LangOrWildcard::Lang(lang) => Stem::Language(lang.clone()).into(),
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
                value_expr: Some(value_expr),
                ..
            } => for_each_triple_expr(value_expr, f),
            shex_ast::TripleExpr::TripleConstraint { .. } | shex_ast::TripleExpr::Ref(_) => {},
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
        // A model has no triple terms and no reifiers
        ShapeExpr::Ref(_) | ShapeExpr::External | ShapeExpr::NodeConstraint(_) | ShapeExpr::TripleTermConstraint(_) => {
        },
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
        let start = coshamo.start().map(to_shape_expr).transpose()?;
        let mut schema = Schema::default().with_prefixmap(Some(prefixmap)).with_start(start);
        let extended = coshamo.extended_shapes();
        for (label, shape) in coshamo.shapes() {
            // `EXTENDS` ignores the `EXTRA` of the extended shape
            let use_extra = !extended.contains(label);
            schema.add_shape(label.into(), self.convert_shape(shape, use_extra)?, false);
        }
        Ok(schema)
    }

    fn convert_shape(&self, shape: &Shape, use_extra: bool) -> Result<ShapeExpr> {
        let mut constraints = Vec::new();
        // In one shape, two expressions on the same path would match different triples
        let mut paths: BTreeSet<Path> = shape.properties().keys().cloned().collect();
        let mut others = Vec::new();
        let mut extra = BTreeSet::new();
        let members = shape.members();
        for expression in &members {
            if let TripleExpr::Property(path, property) = expression {
                constraints.push(to_triple_constraint(path, property)?);
            } else if expression.paths().is_disjoint(&paths) {
                paths.extend(expression.paths());
                let (expression, others) = if use_extra {
                    expression.split_extra()
                } else {
                    (expression.clone(), BTreeSet::new())
                };
                constraints.push(to_triple_expr(&expression)?);
                extra.extend(others);
            } else {
                others.push(expression);
            }
        }
        if shape.closed() {
            let missing = others.iter().flat_map(|e| e.paths()).filter(Path::is_predicate);
            for path in missing.collect::<BTreeSet<_>>().difference(&paths) {
                let any = Property::new(ValueConstraint::Any, Cardinality::ANY);
                constraints.push(to_triple_constraint(path, &any)?);
            }
        }
        if self.target_class_constraints && !shape.target_classes().is_empty() {
            let rdf_type = Path::from(IriS::rdf_type());
            match shape.properties().get(&rdf_type) {
                None if !shape.expressions().iter().any(|e| e.paths().contains(&rdf_type)) => {
                    extra.insert(IriS::rdf_type());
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
        let is_any =
            triple_expr.is_none() && !shape.closed() && shape.extends().is_empty() && shape.annotations().is_empty();
        let extends = Some(shape.extends().iter().map(Into::into).collect::<Vec<_>>()).filter(|e| !e.is_empty());
        let closed = shape.closed().then_some(true);
        let triples = ShapeExpr::shape(
            shex_ast::Shape::new(closed, to_extra(extra), triple_expr)
                .with_extends(extends)
                .with_annotations(to_annotations(shape.annotations())),
        );
        let mut exprs = to_shape_exprs(&shape.constraint().conjuncts())?;
        if !is_any || exprs.is_empty() {
            exprs.insert(shape.position().min(exprs.len()), triples);
        }
        for other in others {
            let (expression, extra) = other.split_extra();
            let triple_expr = to_triple_expr(&expression)?;
            let shape = shex_ast::Shape::new(None, to_extra(extra), Some(triple_expr));
            exprs.push(ShapeExpr::shape(shape));
        }
        Ok(single_or(exprs, ShapeExpr::and))
    }
}

impl CoShaMo {
    /// The property paths and the constraints on sets of values, such as `uniqueLang`. ShEx has
    /// neither. The conversion to ShEx can have other errors, for example for a bound that is not a
    /// number.
    pub fn shex_obstacles(&self) -> Vec<Obstacle> {
        fn visit(constraint: &ValueConstraint, reasons: &mut BTreeSet<String>) {
            match constraint {
                ValueConstraint::Shape(shape) => visit_shape(shape, reasons),
                ValueConstraint::And(constraints) | ValueConstraint::Or(constraints) => {
                    constraints.iter().for_each(|c| visit(c, reasons));
                },
                ValueConstraint::Not(constraint) => visit(constraint, reasons),
                _ => {},
            }
        }
        fn visit_shape(shape: &Shape, reasons: &mut BTreeSet<String>) {
            visit(shape.constraint(), reasons);
            let expressions = shape.expressions().iter().flat_map(TripleExpr::properties);
            for (path, property) in shape.properties().iter().chain(expressions) {
                if path.predicate().is_none() {
                    reasons.insert(format!("the property path {path}, which is not supported in ShEx yet"));
                }
                for constraint in property.set_constraints() {
                    reasons.insert(format!(
                        "the constraint {constraint} on {path}, which is not supported in ShEx yet"
                    ));
                }
                visit(property.value(), reasons);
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
fn to_shape_exprs(conjuncts: &[&ValueConstraint]) -> Result<Vec<ShapeExpr>> {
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
            other => to_shape_expr(other)?,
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
                | ValueConstraint::NodeKind(NodeKind::Iri | NodeKind::Literal | NodeKind::IriOrLiteral)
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

fn to_shape_expr(value: &ValueConstraint) -> Result<ShapeExpr> {
    if let Some(values) = to_value_set(value) {
        return Ok(ShapeExpr::node_constraint(NodeConstraint::new().with_values(values)));
    }
    let convert_all = |constraints: &OrderedSet<ValueConstraint>| {
        let exprs = constraints.iter().map(to_shape_expr);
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
        | ValueConstraint::Language(_) => single_or(to_shape_exprs(&[value])?, ShapeExpr::and),
        ValueConstraint::And(_) => single_or(to_shape_exprs(&value.conjuncts())?, ShapeExpr::and),
        ValueConstraint::Or(constraints) => single_or(convert_all(constraints)?, ShapeExpr::or),
        ValueConstraint::Not(constraint) => ShapeExpr::shape_not(to_shape_expr(constraint)?),
        ValueConstraint::Shape(shape) => CoShaMo2ShEx::default().convert_shape(shape, true)?,
    })
}

fn to_extra(predicates: BTreeSet<IriS>) -> Option<Vec<IriRef>> {
    let predicates: Vec<_> = predicates.into_iter().map(IriRef::iri).collect();
    (!predicates.is_empty()).then_some(predicates)
}

fn to_triple_expr(expression: &TripleExpr) -> Result<shex_ast::TripleExpr> {
    let (members, cardinality) = match expression {
        TripleExpr::Property(path, property) => return to_triple_constraint(path, property),
        TripleExpr::EachOf(members, cardinality) | TripleExpr::OneOf(members, cardinality) => (members, *cardinality),
    };
    let members = members.iter().map(|e| Ok(to_triple_expr(e)?.into()));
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

fn to_triple_constraint(path: &Path, property: &Property) -> Result<shex_ast::TripleExpr> {
    let value_expr = match property.value() {
        ValueConstraint::Any => None,
        value => Some(to_shape_expr(value)?),
    };
    let (min, max) = to_min_max(property.cardinality())?;
    let predicate = path
        .predicate()
        .ok_or_else(|| CoShaMoError::not_implemented(format!("the property path {path} in ShEx")))?;
    Ok(shex_ast::TripleExpr::triple_constraint(
        None,
        path.is_inverse().then_some(true),
        IriRef::iri(predicate.clone()),
        value_expr,
        min,
        max,
    )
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
    const SKIPPABLE: [(&str, &str); 9] = [
        ("ABSTRACT :S { :p . }", "ABSTRACT"),
        (":S { :p . ; ( :q . | :r . ) // :a 1 }", "annotations"),
        (":S { :p . %:act{ x %} }", "semantic actions"),
        (":S { :p . } %:act{ x %}", "semantic actions"),
        (":S { :p . ; NONASSERTED :q . }", "NONASSERTED triple constraints"),
        (":S { :p . ; NONASSERTED . . }", "NONASSERTED triple constraints"),
        (":S { :p . {| :q . |} }", "reifier constraints"),
        (":S CLOSED NONASSERTED { :p . }", "CLOSED or EXTRA for NONASSERTED"),
        (":S EXTRA NONASSERTED :p { :p . }", "CLOSED or EXTRA for NONASSERTED"),
    ];

    /// These features hide a property or a value constraint.
    const NOT_SKIPPABLE: [(&str, &str); 3] = [
        (":S { :p BNODE /x/ }", "string facets on blank nodes"),
        (":S EXTERNAL", "EXTERNAL"),
        (":S { :p <<( . :q . )>> }", "triple term constraints"),
    ];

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

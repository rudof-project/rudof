//! Conversions between CoShaMo and ShEx.

use crate::{
    Cardinality, CoShaMo, CoShaMoError, ConversionOptions, NodeKind, Property, Shape, ShapeLabel, ValueConstraint,
};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use shex_ast::{BNode, NodeConstraint, ObjectValue, Schema, ShapeExpr, ShapeExprLabel, TripleExpr, ValueSetValue};
use std::collections::BTreeSet;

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
        match schema.start() {
            None => {},
            Some(ShapeExpr::Ref(_)) => options.unsupported_info_if(true, "ShEx start")?,
            Some(_) => options.unsupported("ShEx start with a nested shape")?,
        }
        options.unsupported_if(schema.start_actions().is_some(), "ShEx start actions")?;

        let prefixmap = schema.prefixmap().unwrap_or_default();
        let mut coshamo = CoShaMo::new().with_prefixmap(prefixmap.clone());
        for decl in schema.shapes().unwrap_or_default() {
            options.unsupported_if(decl.is_abstract, "ShEx ABSTRACT")?;
            coshamo.add_shape(
                convert_label(decl.id(), &prefixmap)?,
                self.convert_shape(&decl.shape_expr, &prefixmap)?,
            )?;
        }
        Ok(coshamo)
    }

    /// Converts one shape. `prefixmap` resolves its prefixed names.
    pub fn convert_shape(&self, shape_expr: &ShapeExpr, prefixmap: &PrefixMap) -> Result<Shape> {
        let shape = match shape_expr {
            ShapeExpr::Shape(shape) => shape,
            other => {
                return Err(CoShaMoError::not_implemented(format!(
                    "{} as a shape",
                    shape_expr_name(other)
                )));
            },
        };
        let options = &self.options;
        options.unsupported_if(is_not_empty(&shape.extra), "ShEx EXTRA")?;
        options.unsupported_if(is_not_empty(&shape.extends), "ShEx EXTENDS")?;
        options.unsupported_if(is_not_empty(&shape.sem_acts), "ShEx semantic actions")?;
        options.unsupported_info_if(is_not_empty(&shape.annotations), "ShEx annotations")?;

        let mut result = Shape::new().with_closed(shape.is_closed());
        if let Some(triple_expr) = shape.triple_expr() {
            self.add_triple_expr(&triple_expr, prefixmap, &mut result)?;
        }
        Ok(result)
    }

    fn add_triple_expr(&self, triple_expr: &TripleExpr, prefixmap: &PrefixMap, shape: &mut Shape) -> Result<()> {
        let options = &self.options;
        match triple_expr {
            TripleExpr::EachOf {
                expressions,
                min,
                max,
                sem_acts,
                annotations,
                ..
            } => {
                options.unsupported_if(
                    convert_cardinality(*min, *max)? != Cardinality::ONE,
                    "ShEx cardinality of a group",
                )?;
                options.unsupported_if(is_not_empty(sem_acts), "ShEx semantic actions")?;
                options.unsupported_info_if(is_not_empty(annotations), "ShEx annotations")?;
                expressions
                    .iter()
                    .try_for_each(|e| self.add_triple_expr(&e.te, prefixmap, shape))
            },
            TripleExpr::TripleConstraint {
                negated,
                inverse,
                predicate,
                value_expr,
                min,
                max,
                sem_acts,
                annotations,
                ..
            } => {
                options.unsupported_if(*negated == Some(true), "ShEx negated triple constraints")?;
                options.unsupported_if(*inverse == Some(true), "ShEx inverse triple constraints")?;
                options.unsupported_if(is_not_empty(sem_acts), "ShEx semantic actions")?;
                options.unsupported_info_if(is_not_empty(annotations), "ShEx annotations")?;
                let value = match value_expr {
                    Some(value_expr) if !options.ignore_value_constraints() => {
                        self.convert_value_expr(value_expr, prefixmap)?
                    },
                    _ => ValueConstraint::Any,
                };
                let property = Property::new(value, convert_cardinality(*min, *max)?);
                // In ShEx, each constraint on the predicate matches different triples
                let previous = shape.add_property(resolve(predicate, prefixmap)?, property);
                options.unsupported_if(
                    previous.is_some(),
                    "several ShEx triple constraints on the same predicate",
                )
            },
            TripleExpr::OneOf { .. } => Err(CoShaMoError::not_implemented("ShEx OneOf (|)")),
            TripleExpr::Ref(_) => Err(CoShaMoError::not_implemented("ShEx triple expression references (&)")),
        }
    }

    fn convert_value_expr(&self, value_expr: &ShapeExpr, prefixmap: &PrefixMap) -> Result<ValueConstraint> {
        match value_expr {
            ShapeExpr::Ref(label) => Ok(ValueConstraint::Ref(convert_label(label, prefixmap)?)),
            ShapeExpr::ShapeAnd { shape_exprs } => Ok(ValueConstraint::and(
                shape_exprs
                    .iter()
                    .map(|e| self.convert_value_expr(&e.se, prefixmap))
                    .collect::<Result<Vec<_>>>()?,
            )),
            ShapeExpr::Shape(shape) => self.convert_class(shape, prefixmap),
            ShapeExpr::NodeConstraint(nc) => {
                let datatype = nc.datatype().map(|d| resolve(&d, prefixmap)).transpose()?;
                let value = ValueConstraint::and(
                    datatype
                        .map(ValueConstraint::Datatype)
                        .into_iter()
                        .chain(nc.node_kind().map(|nk| ValueConstraint::NodeKind(nk.into()))),
                );
                if value == ValueConstraint::Any {
                    return Err(CoShaMoError::not_implemented(
                        "ShEx node constraints without a datatype or a node kind",
                    ));
                }
                let options = &self.options;
                options.unsupported_if(is_not_empty(&nc.facets()), "ShEx facets")?;
                options.unsupported_if(nc.values().is_some(), "ShEx value sets")?;
                options.unsupported_if(is_not_empty(&nc.sem_acts()), "ShEx semantic actions")?;
                options.unsupported_info_if(is_not_empty(&nc.annotations()), "ShEx annotations")?;
                Ok(value)
            },
            other => Err(CoShaMoError::not_implemented(format!(
                "{} as a value expression",
                shape_expr_name(other)
            ))),
        }
    }

    /// Converts `EXTRA a { a [ :C ] }`, the only nested shape that the model can represent.
    fn convert_class(&self, shape: &shex_ast::Shape, prefixmap: &PrefixMap) -> Result<ValueConstraint> {
        let not_a_class = || CoShaMoError::not_implemented("a nested ShEx shape as a value expression");
        let Some(TripleExpr::TripleConstraint {
            id: None,
            negated: None | Some(false),
            inverse: None | Some(false),
            predicate,
            value_expr: Some(value_expr),
            min,
            max,
            sem_acts: None,
            annotations: None,
        }) = shape.triple_expr()
        else {
            return Err(not_a_class());
        };
        let ShapeExpr::NodeConstraint(nc) = &*value_expr else {
            return Err(not_a_class());
        };
        let values = nc.values().unwrap_or_default();
        let [ValueSetValue::ObjectValue(ObjectValue::IriRef(class))] = values.as_slice() else {
            return Err(not_a_class());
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
            return Err(not_a_class());
        }
        let mut allows_other_types = false;
        for extra in shape.extra.iter().flatten() {
            allows_other_types |= resolve(extra, prefixmap)? == rdf_type;
        }
        self.options
            .unsupported_if(!allows_other_types, "a ShEx shape { a [ :C ] } without EXTRA a")?;
        Ok(ValueConstraint::Class(resolve(class, prefixmap)?))
    }
}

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

    pub fn convert(&self, coshamo: &CoShaMo) -> Result<Schema> {
        let prefixmap = coshamo.prefixmap().clone().without_rich_qualifying();
        let mut schema = Schema::default().with_prefixmap(Some(prefixmap));
        for (label, shape) in coshamo.shapes() {
            schema.add_shape(label.into(), ShapeExpr::shape(self.convert_shape(shape)?), false);
        }
        Ok(schema)
    }

    fn convert_shape(&self, shape: &Shape) -> Result<shex_ast::Shape> {
        let mut constraints = shape
            .properties()
            .iter()
            .map(|(predicate, property)| to_triple_constraint(predicate, property))
            .collect::<Result<Vec<_>>>()?;
        let mut extra = None;
        if self.target_class_constraints && !shape.target_classes().is_empty() {
            match shape.properties().get(&IriS::rdf_type()) {
                None => extra = Some(vec![IriRef::iri(IriS::rdf_type())]),
                // This constraint matches the other types
                Some(p) if *p == Property::new(ValueConstraint::Any, Cardinality::new(0, None)) => {},
                Some(_) => {
                    return Err(CoShaMoError::not_implemented(
                        "a constraint for the target classes of a shape that also constrains rdf:type",
                    ));
                },
            }
            constraints.push(type_constraint(shape.target_classes()));
        }
        let triple_expr = match constraints.len() {
            0 | 1 => constraints.pop(),
            _ => Some(TripleExpr::each_of(constraints)),
        };
        let closed = shape.closed().then_some(true);
        Ok(shex_ast::Shape::new(closed, extra, triple_expr))
    }
}

/// `a [ :C1 :C2 ]`. A node can have several of the classes.
fn type_constraint(classes: &BTreeSet<IriS>) -> TripleExpr {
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
    TripleExpr::triple_constraint(None, None, rdf_type, Some(value_expr), min, max)
}

fn to_value_expr(value: &ValueConstraint) -> Result<Option<ShapeExpr>> {
    Ok(Some(match value {
        ValueConstraint::Any => return Ok(None),
        ValueConstraint::Datatype(datatype) => {
            ShapeExpr::node_constraint(NodeConstraint::new().with_datatype(IriRef::iri(datatype.clone())))
        },
        ValueConstraint::NodeKind(node_kind) => {
            ShapeExpr::node_constraint(NodeConstraint::new().with_node_kind(to_node_kind(*node_kind)?))
        },
        // Without EXTRA, an instance of the class could not have other types
        ValueConstraint::Class(class) => ShapeExpr::shape(shex_ast::Shape::new(
            None,
            Some(vec![IriRef::iri(IriS::rdf_type())]),
            Some(type_constraint(&BTreeSet::from([class.clone()]))),
        )),
        ValueConstraint::Ref(label) => ShapeExpr::shape_ref(label.into()),
        ValueConstraint::And(_) => {
            let exprs = value.conjuncts().into_iter().map(to_value_expr);
            ShapeExpr::and(exprs.filter_map(Result::transpose).collect::<Result<Vec<_>>>()?)
        },
    }))
}

fn to_triple_constraint(predicate: &IriS, property: &Property) -> Result<TripleExpr> {
    let value_expr = to_value_expr(property.value())?;
    let cardinality = property.cardinality();
    let (min, max) = if cardinality == Cardinality::ONE {
        (None, None)
    } else {
        let bound = |n: u32| {
            i32::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
                cardinality: cardinality.to_string(),
            })
        };
        let max = cardinality.max().map(bound).transpose()?.unwrap_or(UNBOUNDED);
        (Some(bound(cardinality.min())?), Some(max))
    };
    Ok(TripleExpr::triple_constraint(
        None,
        None,
        IriRef::iri(predicate.clone()),
        value_expr,
        min,
        max,
    ))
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

fn shape_expr_name(shape_expr: &ShapeExpr) -> &'static str {
    match shape_expr {
        ShapeExpr::ShapeOr { .. } => "ShEx OR",
        ShapeExpr::ShapeAnd { .. } => "ShEx AND",
        ShapeExpr::ShapeNot { .. } => "ShEx NOT",
        ShapeExpr::NodeConstraint(_) => "a ShEx node constraint",
        ShapeExpr::Shape(_) => "a nested ShEx shape",
        ShapeExpr::External => "ShEx EXTERNAL",
        ShapeExpr::Ref(_) => "a ShEx shape reference",
    }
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

fn to_node_kind(node_kind: NodeKind) -> Result<shex_ast::NodeKind> {
    match node_kind {
        NodeKind::Iri => Ok(shex_ast::NodeKind::Iri),
        NodeKind::BNode => Ok(shex_ast::NodeKind::BNode),
        NodeKind::Literal => Ok(shex_ast::NodeKind::Literal),
        NodeKind::NonLiteral => Ok(shex_ast::NodeKind::NonLiteral),
        NodeKind::BNodeOrLiteral | NodeKind::IriOrLiteral => {
            Err(CoShaMoError::not_implemented(format!("node kind {node_kind} in ShEx")))
        },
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
    const SKIPPABLE: [(&str, &str); 15] = [
        ("start = @:S\n:S { :p . }", "start"),
        ("ABSTRACT :S { :p . }", "ABSTRACT"),
        ("start = { :q . }\n:S { :p . }", "start with a nested shape"),
        (":S { :p { a [ :C ] } }", "without EXTRA"),
        (":S EXTRA :p { :p . }", "EXTRA"),
        (":S { :p . } // :a 1", "annotations"),
        (":S { :p . // :a 1 }", "annotations"),
        (":S { :p . %:act{ x %} }", "semantic actions"),
        (":S { ^:p . }", "inverse"),
        (":S { (:p . ; :q .)+ }", "cardinality of a group"),
        (":S { :p xsd:string + ; :p xsd:integer }", "same predicate"),
        (":S { :p xsd:string MAXLENGTH 5 }", "facets"),
        (":S { :p IRI /x/ }", "facets"),
        (":S { :p . } %:act{ x %}", "semantic actions"),
        (":T { }\n:S EXTENDS @:T { :p . }", "EXTENDS"),
    ];

    /// These features hide a property or a value constraint.
    const NOT_SKIPPABLE: [(&str, &str); 12] = [
        (":S { :p . | :q . }", "OneOf"),
        (":S { :p . } OR { :q . }", "OR as a shape"),
        (":S { :p . } AND { :q . }", "AND as a shape"),
        (":S NOT { :p . }", "NOT as a shape"),
        (":S IRI", "node constraint as a shape"),
        (":S { :p [ 1 2 ] }", "without a datatype"),
        (":S { :p { :q . } }", "nested ShEx shape as a value"),
        (":S { :p EXTRA a { a [ :C :D ] } }", "nested ShEx shape as a value"),
        (":S { :p EXTRA a { a [ :C ] + } }", "nested ShEx shape as a value"),
        (":S { :p EXTRA a CLOSED { a [ :C ] } }", "nested ShEx shape as a value"),
        (":S { :p IRI OR @:S }", "OR as a value"),
        (":S EXTERNAL", "EXTERNAL"),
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
        }
    }

    #[test]
    fn conformance_only_skips_what_does_not_change_the_conformance() {
        let options = ConversionOptions::new().with_conformance_only(true);
        for (shex, feature) in SKIPPABLE {
            let skipped = matches!(feature, "start" | "annotations");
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

    #[test]
    fn node_kinds_without_equivalent_in_shex_are_errors() {
        for node_kind in ["BNodeOrLiteral", "IRIOrLiteral"] {
            let coshamo = CoShaMo::from_yaml(&format!(
                "shapes: {{ _:s: {{ properties: {{ <http://e.org/p>: {{ nodeKind: {node_kind} }} }} }} }}"
            ))
            .unwrap();
            let error = coshamo2shex(&coshamo).unwrap_err().to_string();
            assert!(error.contains(node_kind), "{error}");
        }
    }
}

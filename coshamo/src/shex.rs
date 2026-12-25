//! Conversions between CoShaMo and ShEx.

use crate::{
    Cardinality, CoShaMo, CoShaMoError, ConversionOptions, NodeKind, Property, Shape, ShapeLabel, ValueConstraint,
};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use shex_ast::{BNode, NodeConstraint, Schema, ShapeExpr, ShapeExprLabel, TripleExpr};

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
        options.unsupported_if(schema.start().is_some(), "ShEx start")?;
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
        options.unsupported_if(shape.is_closed(), "ShEx CLOSED")?;
        options.unsupported_if(is_not_empty(&shape.extra), "ShEx EXTRA")?;
        options.unsupported_if(is_not_empty(&shape.extends), "ShEx EXTENDS")?;
        options.unsupported_if(is_not_empty(&shape.sem_acts), "ShEx semantic actions")?;
        options.unsupported_if(is_not_empty(&shape.annotations), "ShEx annotations")?;

        let mut result = Shape::new();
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
                options.unsupported_if(is_not_empty(annotations), "ShEx annotations")?;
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
                options.unsupported_if(is_not_empty(annotations), "ShEx annotations")?;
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
            ShapeExpr::NodeConstraint(nc) => {
                let value = if let Some(datatype) = nc.datatype() {
                    ValueConstraint::Datatype(resolve(&datatype, prefixmap)?)
                } else if let Some(node_kind) = nc.node_kind() {
                    ValueConstraint::NodeKind(node_kind.into())
                } else {
                    return Err(CoShaMoError::not_implemented(
                        "ShEx node constraints without a datatype or a node kind",
                    ));
                };
                let options = &self.options;
                options.unsupported_if(
                    nc.datatype().is_some() && nc.node_kind().is_some(),
                    "ShEx node constraints with a datatype and a node kind",
                )?;
                options.unsupported_if(is_not_empty(&nc.facets()), "ShEx facets")?;
                options.unsupported_if(nc.values().is_some(), "ShEx value sets")?;
                options.unsupported_if(is_not_empty(&nc.sem_acts()), "ShEx semantic actions")?;
                options.unsupported_if(is_not_empty(&nc.annotations()), "ShEx annotations")?;
                Ok(value)
            },
            other => Err(CoShaMoError::not_implemented(format!(
                "{} as a value expression",
                shape_expr_name(other)
            ))),
        }
    }
}

/// Converts a model to a ShEx schema.
pub fn coshamo2shex(coshamo: &CoShaMo) -> Result<Schema> {
    let prefixmap = coshamo.prefixmap().clone().without_rich_qualifying();
    let mut schema = Schema::default().with_prefixmap(Some(prefixmap));
    for (label, shape) in coshamo.shapes() {
        let mut constraints = shape
            .properties()
            .iter()
            .map(|(predicate, property)| to_triple_constraint(predicate, property))
            .collect::<Result<Vec<_>>>()?;
        let triple_expr = match constraints.len() {
            0 | 1 => constraints.pop(),
            _ => Some(TripleExpr::each_of(constraints)),
        };
        let shape = shex_ast::Shape::new(None, None, triple_expr);
        schema.add_shape(label.into(), ShapeExpr::shape(shape), false);
    }
    Ok(schema)
}

fn to_triple_constraint(predicate: &IriS, property: &Property) -> Result<TripleExpr> {
    let value_expr = match property.value() {
        ValueConstraint::Any => None,
        ValueConstraint::Datatype(datatype) => Some(ShapeExpr::node_constraint(
            NodeConstraint::new().with_datatype(IriRef::iri(datatype.clone())),
        )),
        ValueConstraint::NodeKind(node_kind) => Some(ShapeExpr::node_constraint(
            NodeConstraint::new().with_node_kind(to_node_kind(*node_kind)?),
        )),
        ValueConstraint::Ref(label) => Some(ShapeExpr::shape_ref(label.into())),
    };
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
    const SKIPPABLE: [(&str, &str); 14] = [
        ("start = @:S\n:S { :p . }", "start"),
        ("ABSTRACT :S { :p . }", "ABSTRACT"),
        (":S CLOSED { :p . }", "CLOSED"),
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
    const NOT_SKIPPABLE: [(&str, &str); 9] = [
        (":S { :p . | :q . }", "OneOf"),
        (":S { :p . } OR { :q . }", "OR as a shape"),
        (":S { :p . } AND { :q . }", "AND as a shape"),
        (":S NOT { :p . }", "NOT as a shape"),
        (":S IRI", "node constraint as a shape"),
        (":S { :p [ 1 2 ] }", "without a datatype"),
        (":S { :p { :q . } }", "nested ShEx shape as a value"),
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

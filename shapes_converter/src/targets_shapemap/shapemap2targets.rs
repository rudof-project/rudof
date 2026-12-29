use super::{TargetsShapeMapError, class_of_instances_query};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use shacl::ir::node_exprs::{Iri, Literal};
use shacl::ir::{IRNodeExpr, IRSchema, IRTarget};
use shacl::types::Target;
use shex_ast::shapemap::{NodeSelector, Pattern, QueryShapeMap, SHACLPathRef, ShapeSelector};
use shex_ast::{ObjectValue, Schema as ShExSchema, ShapeExpr, ShapeExprLabel};

/// Converts a ShEx shape map to targets of a SHACL shapes graph.
#[derive(Clone, Debug, Default)]
pub struct ShapeMap2Targets;

impl ShapeMap2Targets {
    pub fn new() -> Self {
        ShapeMap2Targets
    }

    /// Adds the targets to `shapes`, which is the result of converting `schema` to SHACL. If there is an error, `shapes` does not change.
    pub fn add_targets(
        &self,
        shapes: &mut IRSchema,
        shapemap: &QueryShapeMap,
        schema: &ShExSchema,
    ) -> Result<(), TargetsShapeMapError> {
        let mut targets = Vec::new();
        for association in shapemap.iter() {
            let shape = shape_id(&association.shape_selector, shapemap, schema)?;
            if shapes.get_shape(&shape).is_none() {
                return Err(TargetsShapeMapError::ShapeNotFound {
                    shape: shape.to_string(),
                });
            }
            let target = target(&association.node_selector, &shapemap.nodes_prefixmap())?;
            targets.push((shape, target));
        }
        for (shape, target) in targets {
            shapes
                .add_targets(&shape, vec![target])
                .map_err(|_| TargetsShapeMapError::ShapeNotFound {
                    shape: shape.to_string(),
                })?;
        }
        Ok(())
    }
}

fn shape_id(
    selector: &ShapeSelector,
    shapemap: &QueryShapeMap,
    schema: &ShExSchema,
) -> Result<Object, TargetsShapeMapError> {
    let start = match selector {
        ShapeSelector::Label(label) if *label != ShapeExprLabel::Start => {
            return label_id(label, &shapemap.shapes_prefixmap());
        },
        _ => schema.start(),
    };
    match start {
        Some(ShapeExpr::Ref(label)) if label != ShapeExprLabel::Start => {
            label_id(&label, &schema.prefixmap().unwrap_or_default())
        },
        _ => Err(TargetsShapeMapError::NoStartLabel),
    }
}

fn label_id(label: &ShapeExprLabel, prefixmap: &PrefixMap) -> Result<Object, TargetsShapeMapError> {
    match label {
        ShapeExprLabel::IriRef { value } => Ok(Object::Iri(resolve(value, prefixmap)?)),
        ShapeExprLabel::BNode { value } => Ok(Object::BlankNode(value.value().to_owned())),
        ShapeExprLabel::Start => Err(TargetsShapeMapError::NoStartLabel),
    }
}

fn target(selector: &NodeSelector, prefixmap: &PrefixMap) -> Result<IRTarget, TargetsShapeMapError> {
    let unsupported = || TargetsShapeMapError::UnsupportedNodeSelector {
        selector: format!("{selector:?}"),
    };
    match selector {
        NodeSelector::Node(ObjectValue::IriRef(iri)) => {
            Ok(Target::Node(IRNodeExpr::Iri(Iri::new(resolve(iri, prefixmap)?))))
        },
        NodeSelector::Node(ObjectValue::Literal(literal)) => {
            Ok(Target::Node(IRNodeExpr::Literal(Literal::new(literal.clone()))))
        },
        NodeSelector::TriplePattern {
            subject,
            path: SHACLPathRef::Predicate { pred },
            object,
        } => {
            let predicate = resolve(pred, prefixmap)?;
            match (subject, object) {
                (Pattern::Focus, Pattern::Wildcard) => Ok(Target::SubjectsOf(predicate)),
                (Pattern::Wildcard, Pattern::Focus) => Ok(Target::ObjectsOf(predicate)),
                (Pattern::Focus, Pattern::Node(ObjectValue::IriRef(class))) if predicate == IriS::rdf_type() => {
                    Ok(Target::Class(Object::Iri(resolve(class, prefixmap)?)))
                },
                _ => Err(unsupported()),
            }
        },
        NodeSelector::Sparql { query } => class_of_instances_query(query)
            .map(|class| Target::Class(Object::Iri(class)))
            .ok_or_else(unsupported),
        // A blank node of the shapes graph is not a node of the data, and SHACL 1.0 has no triple terms
        NodeSelector::Node(ObjectValue::TripleTerm(_))
        | NodeSelector::TripleTerm(_)
        | NodeSelector::BNode(_)
        | NodeSelector::TriplePattern { .. }
        | NodeSelector::Generic { .. } => Err(unsupported()),
    }
}

fn resolve(iri: &IriRef, prefixmap: &PrefixMap) -> Result<IriS, TargetsShapeMapError> {
    prefixmap
        .resolve_iriref(iri.clone())
        .map_err(|e| TargetsShapeMapError::UnresolvedName {
            name: iri.to_string(),
            error: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use coshamo::{ShEx2CoShaMo, coshamo2shacl};
    use shex_ast::{ShExParser, ShapeMapParser};

    fn parse(schema: &str, shapemap: &str) -> (ShExSchema, QueryShapeMap, IRSchema) {
        let schema = format!("PREFIX : <http://example.org/>\n{schema}");
        let schema = ShExParser::parse(&schema, None, &IriS::new_unchecked("http://example.org/schema")).unwrap();
        let prefixmap = schema.prefixmap();
        let shapemap = ShapeMapParser::parse(shapemap, &prefixmap, &None, &prefixmap, &None).unwrap();
        let shapes = coshamo2shacl(&ShEx2CoShaMo::default().convert(&schema).unwrap()).unwrap();
        (schema, shapemap, shapes)
    }

    fn targets(schema: &str, shapemap: &str) -> Result<Vec<String>, TargetsShapeMapError> {
        let (schema, shapemap, mut shapes) = parse(schema, shapemap);
        let result = ShapeMap2Targets::new().add_targets(&mut shapes, &shapemap, &schema);
        let targets = shapes.iter().flat_map(|(_, shape)| shape.targets());
        let targets: Vec<String> = targets.map(ToString::to_string).collect();
        if result.is_err() {
            assert!(targets.is_empty(), "{targets:?}");
        }
        result.map(|()| targets)
    }

    #[test]
    fn a_shape_can_have_several_targets() {
        let targets = targets(":S { }", ":n@:S, { FOCUS a :C }@:S, { FOCUS :p _ }@:S").unwrap();
        assert_eq!(targets.len(), 3, "{targets:?}");
    }

    #[test]
    fn unsupported_node_selectors_are_errors() {
        for selector in [
            "_:b",
            "{ FOCUS :p :o }",
            "{ :s :p FOCUS }",
            "SPARQL \"SELECT ?x WHERE { ?x ?p ?o }\"",
        ] {
            // The first association is valid, but it is not added
            let error = targets(":S { }", &format!(":n@:S, {selector}@:S")).expect_err(selector);
            assert!(
                matches!(error, TargetsShapeMapError::UnsupportedNodeSelector { .. }),
                "{selector}: {error}"
            );
        }
    }

    #[test]
    fn shapes_that_do_not_exist_are_errors() {
        assert!(matches!(
            targets(":S { }", ":n@:T"),
            Err(TargetsShapeMapError::ShapeNotFound { .. })
        ));
        assert!(matches!(
            targets(":S { }", ":n@START"),
            Err(TargetsShapeMapError::NoStartLabel)
        ));
    }
}

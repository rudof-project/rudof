use super::{TargetsShapeMapError, instances_query};
use prefixmap::IriRef;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use shacl::ir::{IRSchema, IRTarget};
use shacl::types::Target;
use shex_ast::shapemap::{NodeSelector, Pattern, QueryShapeMap, SHACLPathRef, ShapeSelector};
use shex_ast::{BNode, ShapeExprLabel};

/// Converts the targets of a SHACL shapes graph to a ShEx shape map.
///
/// The shape map is for the schema of [`Shacl2ShEx`](crate::Shacl2ShEx), which has the same labels.
#[derive(Clone, Debug, Default)]
pub struct Targets2ShapeMap;

impl Targets2ShapeMap {
    pub fn new() -> Self {
        Targets2ShapeMap
    }

    pub fn convert(&self, shapes: &IRSchema) -> Result<QueryShapeMap, TargetsShapeMapError> {
        let prefixmap = shapes.prefix_map().clone().without_rich_qualifying();
        let mut shapemap = QueryShapeMap::new()
            .with_nodes_prefixmap(&prefixmap)
            .with_shapes_prefixmap(&prefixmap);

        // The shapes graph has no order
        let mut shapes: Vec<_> = shapes.iter_with_targets().collect();
        shapes.sort_by_key(|(id, _)| id.to_string());
        for (id, shape) in shapes {
            for target in shape.targets() {
                let unsupported = || TargetsShapeMapError::UnsupportedTarget {
                    target: target.to_string(),
                    shape: id.to_string(),
                };
                let label = match id {
                    Object::Iri(iri) => ShapeExprLabel::iri(iri.clone()),
                    Object::BlankNode(id) => ShapeExprLabel::bnode(BNode::new(id)),
                    _ => return Err(unsupported()),
                };
                let selector = node_selector(target).ok_or_else(unsupported)?;
                shapemap
                    .add_association(selector, &None, ShapeSelector::label(label), &None)
                    .map_err(|e| TargetsShapeMapError::UnresolvedName {
                        name: target.to_string(),
                        error: e.to_string(),
                    })?;
            }
        }
        Ok(shapemap)
    }
}

fn node_selector(target: &IRTarget) -> Option<NodeSelector> {
    let path = |predicate: &IriS| SHACLPathRef::predicate(IriRef::iri(predicate.clone()));
    match target {
        Target::Node(expr) => match expr.as_constant()? {
            Object::Iri(iri) => Some(NodeSelector::iri_ref(IriRef::iri(iri))),
            Object::Literal(literal) => Some(NodeSelector::literal(literal)),
            // A blank node of the shapes graph is not a node of the data
            Object::BlankNode(_) | Object::Triple { .. } => None,
        },
        Target::Class(Object::Iri(class)) | Target::ImplicitClass(Object::Iri(class)) => {
            Some(NodeSelector::sparql(&instances_query(class)))
        },
        Target::SubjectsOf(p) => Some(NodeSelector::triple_pattern(
            Pattern::focus(),
            path(p),
            Pattern::wildcard(),
        )),
        Target::ObjectsOf(p) => Some(NodeSelector::triple_pattern(
            Pattern::wildcard(),
            path(p),
            Pattern::focus(),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;

    fn parse(shapes: &str) -> IRSchema {
        let shapes = format!("PREFIX : <http://example.org/>\nPREFIX sh: <http://www.w3.org/ns/shacl#>\n{shapes}");
        IRSchema::from_str(&shapes, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
    }

    fn convert(shapes: &str) -> Result<QueryShapeMap, TargetsShapeMapError> {
        Targets2ShapeMap::new().convert(&parse(shapes))
    }

    #[test]
    fn shapes_are_sorted() {
        let shapemap =
            convert(":T a sh:NodeShape ; sh:targetNode :b . :S a sh:NodeShape ; sh:targetNode :a , \"x\" .").unwrap();
        let shapes: Vec<String> = shapemap.iter().map(|a| a.shape_selector.to_string()).collect();
        assert_eq!(shapes.len(), 3);
        assert!(shapes.is_sorted(), "{shapes:?}");
    }

    #[test]
    fn property_shapes_have_targets() {
        let shapemap = convert(":P a sh:PropertyShape ; sh:path :p ; sh:targetNode :n .").unwrap();
        let shapes: Vec<String> = shapemap.iter().map(|a| a.shape_selector.to_string()).collect();
        assert_eq!(shapes.len(), 1);
        assert!(shapes[0].contains('P'), "{shapes:?}");
    }

    #[test]
    fn unsupported_targets_are_errors() {
        for shapes in [
            // SHACL 1.2
            ":S a sh:NodeShape ; sh:targetWhere [ a sh:NodeShape ; sh:nodeKind sh:IRI ] .",
            ":P a sh:PropertyShape ; sh:path :p ; sh:targetWhere [ a sh:NodeShape ; sh:nodeKind sh:IRI ] .",
        ] {
            let error = convert(shapes).expect_err(shapes);
            assert!(
                matches!(error, TargetsShapeMapError::UnsupportedTarget { .. }),
                "{shapes}: {error}"
            );
        }
    }
}

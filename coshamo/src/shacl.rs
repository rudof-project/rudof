//! Conversions between CoShaMo and SHACL.

use crate::{
    Cardinality, CoShaMo, CoShaMoError, ConversionOptions, NodeKind, Property, Shape, ShapeLabel, ValueConstraint,
};
use prefixmap::IriRef;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::term::Object;
use shacl::ast::{ASTComponent, ASTNodeShape, ASTPropertyShape, ASTSchema, ASTShape};
use shacl::ir::{IRComponent, IRNodeShape, IRPropertyShape, IRSchema, IRShape};
use shacl::types::{Severity, Target};
use std::collections::{BTreeMap, HashMap, HashSet};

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

        let mut node_shapes = Vec::new();
        let mut property_shapes = HashSet::new();
        let mut used_property_shapes = HashSet::new();
        for (id, shape) in schema.iter() {
            match shape {
                IRShape::NodeShape(ns) => {
                    used_property_shapes.extend(ns.property_shapes().iter().copied());
                    node_shapes.push((convert_label(id)?, ns));
                },
                IRShape::PropertyShape(ps) => {
                    used_property_shapes.extend(ps.property_shapes().iter().copied());
                    property_shapes.extend(schema.get_idx(id).copied());
                },
            }
        }
        self.options.unsupported_if(
            !property_shapes.is_subset(&used_property_shapes),
            "SHACL property shapes outside a node shape",
        )?;

        // The shapes graph has no order
        node_shapes.sort_by(|(a, _), (b, _)| a.cmp(b));
        let mut coshamo = CoShaMo::new().with_prefixmap(schema.prefix_map().clone());
        for (label, node_shape) in node_shapes {
            coshamo.add_shape(label, self.convert_shape(node_shape, schema)?)?;
        }
        Ok(coshamo)
    }

    /// Converts one node shape of `schema`.
    pub fn convert_shape(&self, shape: &IRNodeShape, schema: &IRSchema) -> Result<Shape> {
        let options = &self.options;
        if shape.deactivated().is_some() {
            return Err(CoShaMoError::not_implemented("sh:deactivated"));
        }
        let mut target_classes = Vec::new();
        for target in shape.targets() {
            match target {
                Target::Class(Object::Iri(class)) | Target::ImplicitClass(Object::Iri(class)) => {
                    target_classes.push(class.clone());
                },
                Target::Node(_) | Target::SubjectsOf(_) | Target::ObjectsOf(_) | Target::Where(_) => {
                    options.unsupported_info_if(true, "SHACL targets that are not classes")?;
                },
                _ => options.unsupported("malformed SHACL targets")?,
            }
        }
        options.unsupported_info_if(*shape.severity() != Severity::Violation, "sh:severity")?;
        options.unsupported_info_if(shape.message().is_some(), "sh:message")?;
        options.unsupported_info_if(shape.name().is_some(), "sh:name")?;
        options.unsupported_info_if(shape.description().is_some(), "sh:description")?;
        let mut ignored_properties = Vec::new();
        for component in shape.components() {
            match component {
                // These can hide properties
                IRComponent::And(_)
                | IRComponent::Or(_)
                | IRComponent::Not(_)
                | IRComponent::Xone(_)
                | IRComponent::Node(_) => {
                    return Err(CoShaMoError::not_implemented(format!(
                        "{} in a node shape",
                        component_name(component)
                    )));
                },
                IRComponent::Closed(closed) => ignored_properties.extend(closed.ignored_properties().iter().cloned()),
                other => options.unsupported(&format!("{} in a node shape", component_name(other)))?,
            }
        }

        let mut properties: BTreeMap<IriS, Property> = BTreeMap::new();
        for idx in shape.property_shapes() {
            match schema.get_shape_from_idx(idx) {
                Some(IRShape::PropertyShape(ps)) => {
                    let (predicate, property) = self.convert_property_shape(ps, schema)?;
                    // The values satisfy all the property shapes with the same path
                    let property = match properties.remove(&predicate) {
                        Some(previous) => previous.and(property),
                        None => property,
                    };
                    properties.insert(predicate, property);
                },
                _ => {
                    return Err(CoShaMoError::ShaclError {
                        error: format!("a value of sh:property in {} is not a property shape", shape.id()),
                    });
                },
            }
        }
        if shape.closed() {
            for predicate in ignored_properties {
                properties
                    .entry(predicate)
                    .or_insert_with(|| Property::new(ValueConstraint::Any, Cardinality::new(0, None)));
            }
        }
        let mut result = Shape::new()
            .with_closed(shape.closed())
            .with_target_classes(target_classes);
        for (predicate, property) in properties {
            result.add_property(predicate, property);
        }
        Ok(result)
    }

    fn convert_property_shape(&self, shape: &IRPropertyShape, schema: &IRSchema) -> Result<(IriS, Property)> {
        let options = &self.options;
        let predicate = shape.path().pred().cloned().ok_or_else(|| {
            CoShaMoError::not_implemented(format!("SHACL paths other than a predicate: {}", shape.path()))
        })?;
        if shape.deactivated().is_some() {
            return Err(CoShaMoError::not_implemented("sh:deactivated"));
        }
        options.unsupported_info_if(!shape.targets().is_empty(), "SHACL targets of property shapes")?;
        options.unsupported_if(!shape.property_shapes().is_empty(), "sh:property in a property shape")?;
        options.unsupported_if(shape.closed(), "sh:closed in a property shape")?;
        options.unsupported_if(shape.values().is_some(), "sh:values")?;
        options.unsupported_info_if(shape.default_value().is_some(), "sh:defaultValue")?;
        options.unsupported_if(shape.reifier_info().is_some(), "sh:reifierShape")?;
        options.unsupported_info_if(*shape.severity() != Severity::Violation, "sh:severity")?;
        options.unsupported_info_if(shape.message().is_some(), "sh:message")?;
        options.unsupported_info_if(shape.name().is_some(), "sh:name")?;
        options.unsupported_info_if(shape.description().is_some(), "sh:description")?;
        options.unsupported_info_if(shape.order().is_some(), "sh:order")?;

        // Without sh:minCount and sh:maxCount, any number of values is valid
        let mut min = 0;
        let mut max = None;
        let mut values = Vec::new();
        let mut others = Vec::new();
        for component in shape.components() {
            match component {
                IRComponent::MinCount(c) => min = count(c.min_count())?,
                IRComponent::MaxCount(c) => max = Some(count(c.max_count())?),
                _ if options.ignore_value_constraints() => {},
                IRComponent::Datatype(d) => values.push(ValueConstraint::Datatype(d.datatype().clone())),
                IRComponent::NodeKind(nk) => values.push(ValueConstraint::NodeKind(nk.node_kind().into())),
                IRComponent::Class(class) => match class.class_rule() {
                    Object::Iri(class) => values.push(ValueConstraint::Class(class.clone())),
                    _ => others.push("sh:class with a value that is not an IRI".to_owned()),
                },
                IRComponent::Node(node) => match schema.get_shape_from_idx(node.shape()) {
                    Some(IRShape::NodeShape(ns)) => values.push(ValueConstraint::Ref(convert_label(ns.id())?)),
                    Some(IRShape::PropertyShape(_)) => others.push("sh:node with a property shape".to_owned()),
                    None => {
                        return Err(CoShaMoError::ShaclError {
                            error: format!("sh:node of {predicate} has no shape"),
                        });
                    },
                },
                other => others.push(component_name(other)),
            }
        }
        if let Some(other) = others.first() {
            if values.is_empty() {
                return Err(CoShaMoError::not_implemented(format!("{other} in a property shape")));
            }
            options.unsupported(&format!("{other} in a property shape"))?;
        }
        let value = ValueConstraint::and(values);
        Ok((predicate, Property::new(value, Cardinality::new(min, max))))
    }
}

/// Converts a model to a SHACL shapes graph, whose property shapes are blank nodes.
pub fn coshamo2shacl(coshamo: &CoShaMo) -> Result<IRSchema> {
    let mut shapes = HashMap::new();
    let mut ids = (1..)
        .map(|n| format!("property{n}"))
        .filter(|id| coshamo.shape(&ShapeLabel::BNode(id.clone())).is_none())
        .map(Object::BlankNode);
    for (label, shape) in coshamo.shapes() {
        let mut property_shapes = Vec::new();
        for ((predicate, property), id) in shape.properties().iter().zip(ids.by_ref()) {
            let property_shape = ASTPropertyShape::new(id.clone(), SHACLPath::iri(predicate.clone()))
                .with_components(to_components(property)?);
            shapes.insert(id.clone(), ASTShape::property_shape(property_shape));
            property_shapes.push(id);
        }
        let id = Object::from(label);
        let mut components = Vec::new();
        if shape.closed() {
            components.push(ASTComponent::Closed {
                is_closed: true,
                ignored_properties: HashSet::new(),
            });
        }
        let targets = shape.target_classes().iter().cloned();
        let node_shape = ASTNodeShape::new(id.clone())
            .with_components(components)
            .with_targets(targets.map(|class| Target::Class(Object::Iri(class))).collect())
            .with_property_shapes(property_shapes);
        shapes.insert(id, ASTShape::node_shape(node_shape));
    }
    let ast = ASTSchema::new()
        .with_prefixmap(coshamo.prefixmap().clone().without_rich_qualifying())
        .with_shapes(shapes);
    IRSchema::compile(&ast).map_err(|e| CoShaMoError::ShaclError { error: e.to_string() })
}

fn to_components(property: &Property) -> Result<Vec<ASTComponent>> {
    let cardinality = property.cardinality();
    let count = |n: u32| {
        isize::try_from(n).map_err(|_| CoShaMoError::InvalidCardinality {
            cardinality: cardinality.to_string(),
        })
    };
    let mut components = Vec::new();
    let (mut datatypes, mut node_kinds) = (0, 0);
    for constraint in property.value().conjuncts() {
        components.push(match constraint {
            ValueConstraint::Datatype(iri) => {
                datatypes += 1;
                ASTComponent::Datatype(IriRef::iri(iri.clone()))
            },
            ValueConstraint::NodeKind(node_kind) => {
                node_kinds += 1;
                ASTComponent::NodeKind((*node_kind).into())
            },
            ValueConstraint::Class(class) => ASTComponent::Class(Object::Iri(class.clone())),
            ValueConstraint::Ref(label) => ASTComponent::Node(label.into()),
            ValueConstraint::Any | ValueConstraint::And(_) => continue,
        });
    }
    // A property shape has at most one sh:datatype and one sh:nodeKind
    if datatypes > 1 || node_kinds > 1 {
        return Err(CoShaMoError::not_implemented(
            "several datatypes or node kinds of the same values in SHACL",
        ));
    }
    if cardinality.min() > 0 {
        components.push(ASTComponent::MinCount(count(cardinality.min())?));
    }
    if let Some(max) = cardinality.max() {
        components.push(ASTComponent::MaxCount(count(max)?));
    }
    Ok(components)
}

fn count(n: usize) -> Result<u32> {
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

impl From<&shacl::types::NodeKind> for NodeKind {
    fn from(node_kind: &shacl::types::NodeKind) -> Self {
        match node_kind {
            shacl::types::NodeKind::Iri => NodeKind::Iri,
            shacl::types::NodeKind::BNode => NodeKind::BNode,
            shacl::types::NodeKind::Lit => NodeKind::Literal,
            shacl::types::NodeKind::BNodeOrIri => NodeKind::NonLiteral,
            shacl::types::NodeKind::BNodeOrLit => NodeKind::BNodeOrLiteral,
            shacl::types::NodeKind::IriOrLit => NodeKind::IriOrLiteral,
        }
    }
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;

    const PREFIXES: &str = "PREFIX : <http://example.org/>\n\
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
            ":S a sh:NodeShape ; sh:nodeKind sh:IRI ; sh:property [ sh:path :p ] .",
            "sh:nodeKind in a node shape",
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
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:name \"n\" ] .",
            "sh:name",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:description \"d\" ] .",
            "sh:description",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:order 1 ] .",
            "sh:order",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:datatype xsd:string ; sh:maxLength 5 ] .",
            "sh:maxLength",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ] . :P a sh:PropertyShape ; sh:path :q .",
            "outside a node shape",
        ),
    ];

    /// These features hide a property or a value constraint.
    const NOT_SKIPPABLE: [(&str, &str); 6] = [
        (
            ":S a sh:NodeShape ; sh:property [ sh:path [ sh:inversePath :p ] ] .",
            "paths other than a predicate",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:in ( 1 2 ) ] .",
            "sh:in",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:pattern \"x\" ] .",
            "sh:pattern",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:node :P ] , :P . :P sh:path :q .",
            "sh:node with a property shape",
        ),
        (
            ":S a sh:NodeShape ; sh:or ( [ sh:property [ sh:path :p ] ] [ sh:property [ sh:path :q ] ] ) .",
            "sh:or in a node shape",
        ),
        (
            ":S a sh:NodeShape ; sh:property [ sh:path :p ; sh:deactivated true ] .",
            "sh:deactivated",
        ),
    ];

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
                    | "sh:order"
            );
            assert_eq!(convert(options, shapes).is_ok(), skipped, "{shapes}");
        }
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
    fn several_datatypes_are_errors() {
        let coshamo = CoShaMo::from_yaml(
            "shapes: { _:s: { properties: { <http://e.org/p>: { datatype: [<http://e.org/d1>, <http://e.org/d2>] } } } }",
        )
        .unwrap();
        assert!(coshamo2shacl(&coshamo).is_err());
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
            "shapes: { _:property1: { properties: { <http://e.org/p>: { shape: _:property2 } } }, _:property2: {} }",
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

use crate::ast::{ASTNodeShape, ASTSchema};
use crate::ir::Conditions;
use crate::ir::IRTarget;
use crate::ir::component::IRComponent;
use crate::ir::dg::{DependencyGraph, PosNeg};
use crate::ir::error::IRError;
use crate::ir::node_expr::IRNodeExpr;
use crate::ir::schema::IRSchema;
use crate::ir::shape::IRShape;
use crate::ir::shape_label_idx::ShapeLabelIdx;
use crate::types::{Annotations, ClosedInfo, MessageMap, Severity};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub struct IRNodeShape {
    id: Object,
    components: Vec<IRComponent>,
    targets: Vec<IRTarget>,
    property_shapes: Vec<ShapeLabelIdx>,
    conditions: Conditions,
    annotations: Annotations<IRNodeExpr>,
    closed_info: ClosedInfo,
    deactivated: Option<IRNodeExpr>,

    message: Option<MessageMap>,
    severity: Option<Severity>,

    // Notice that SHACL recommendation specifies that sh:name and sh:description should be applied only for property shapes.
    // In SHACL 1.2, it recommends to used rdfs:label and rdfs:comment for name and description.
    // We leave name and description here in case that in the future we want to suppport names and descriptions specifically.
    name: Option<MessageMap>,
    description: Option<MessageMap>,

    group: Option<Object>,
    // source_iri: S::Iri
}

impl IRNodeShape {
    pub fn new(id: Object) -> Self {
        IRNodeShape {
            id,
            components: Vec::new(),
            targets: Vec::new(),
            property_shapes: Vec::new(),
            conditions: Conditions::default(),
            annotations: Annotations::default(),
            closed_info: ClosedInfo::No,
            deactivated: None,
            message: None,
            severity: None,
            name: None,
            description: None,
            group: None,
        }
    }

    #[must_use]
    pub fn with_annotations(mut self, annotations: Annotations<IRNodeExpr>) -> Self {
        self.annotations = annotations;
        self
    }

    #[must_use]
    pub fn with_conditions(mut self, conditions: Conditions) -> Self {
        self.conditions = conditions;
        self
    }

    #[must_use]
    pub fn with_components(mut self, components: Vec<IRComponent>) -> Self {
        self.components = components;
        self
    }

    #[must_use]
    pub fn with_targets(mut self, targets: Vec<IRTarget>) -> Self {
        self.targets = targets;
        self
    }

    pub(crate) fn add_targets(&mut self, targets: Vec<IRTarget>) {
        self.targets.extend(targets);
    }

    #[must_use]
    pub fn with_property_shapes(mut self, property_shapes: Vec<ShapeLabelIdx>) -> Self {
        self.property_shapes = property_shapes;
        self
    }

    #[must_use]
    pub fn with_closed_info(mut self, closed_info: ClosedInfo) -> Self {
        self.closed_info = closed_info;
        self
    }

    #[must_use]
    pub fn with_deactivated(mut self, deactivated: Option<IRNodeExpr>) -> Self {
        self.deactivated = deactivated;
        self
    }

    #[must_use]
    pub fn with_severity(mut self, severity: Option<Severity>) -> Self {
        self.severity = severity;
        self
    }

    #[must_use]
    pub fn with_name(mut self, name: Option<MessageMap>) -> Self {
        self.name = name;
        self
    }

    #[must_use]
    pub fn with_description(mut self, description: Option<MessageMap>) -> Self {
        self.description = description;
        self
    }

    #[must_use]
    pub fn with_group(mut self, group: Option<Object>) -> Self {
        self.group = group;
        self
    }

    #[must_use]
    pub fn with_message(mut self, message: Option<MessageMap>) -> Self {
        self.message = message;
        self
    }

    pub fn id(&self) -> &Object {
        &self.id
    }

    pub fn deactivated(&self) -> Option<&IRNodeExpr> {
        self.deactivated.as_ref()
    }

    /// The severity, the message and `sh:deactivated` in the reifiers of the constraints.
    pub fn annotations(&self) -> &Annotations<IRNodeExpr> {
        &self.annotations
    }

    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    pub fn severity(&self) -> &Severity {
        match &self.severity {
            Some(severity) => severity,
            None => &Severity::Violation,
        }
    }

    pub fn allowed_properties(&self) -> HashSet<IriS> {
        self.closed_info.allowed_properties().unwrap_or_default()
    }

    pub fn components(&self) -> &Vec<IRComponent> {
        &self.components
    }

    pub fn targets(&self) -> &Vec<IRTarget> {
        &self.targets
    }

    pub fn property_shapes(&self) -> &Vec<ShapeLabelIdx> {
        &self.property_shapes
    }

    pub fn closed(&self) -> bool {
        self.closed_info.is_closed()
    }

    pub fn message(&self) -> Option<&MessageMap> {
        self.message.as_ref()
    }

    pub fn name(&self) -> Option<&MessageMap> {
        self.name.as_ref()
    }

    pub fn description(&self) -> Option<&MessageMap> {
        self.description.as_ref()
    }
}

impl IRNodeShape {
    /// Compiles an AST NodeShape to an internal representation NodeShape
    /// It embeds some components like deactivated as boolean attributes of the internal representation of the node shape
    pub fn compile(shape: &ASTNodeShape, ast: &ASTSchema, ir: &mut IRSchema) -> Result<Self, IRError> {
        let mut compiled_components = Vec::new();
        for component in shape.components() {
            let compiled = IRComponent::compile(component, ast, ir)?;
            compiled_components.push(compiled);
        }

        let mut compiled_prop_shapes = Vec::new();
        for prop_shape in shape.property_shapes() {
            let idx = ir.register_shape(prop_shape, None, ast)?;
            compiled_prop_shapes.push(idx);
        }

        let closed_info = shape.get_closed_info(ast)?;

        let deactivated = shape
            .is_deactivated()
            .map(|ns| IRNodeExpr::compile(ns, ast, ir))
            .transpose()?;

        let compiled_targets = shape
            .targets()
            .iter()
            .map(|target| IRTarget::compile(target, ast, ir))
            .collect::<Result<Vec<_>, _>>()?;

        let compiled_node_shape = IRNodeShape::new(shape.id().clone())
            .with_components(compiled_components)
            .with_targets(compiled_targets)
            .with_property_shapes(compiled_prop_shapes)
            .with_closed_info(closed_info)
            .with_deactivated(deactivated)
            .with_annotations(shape.annotations().compile(ast, ir)?)
            .with_conditions(Conditions::compile(shape.conditions(), ast, ir)?)
            .with_severity(shape.severity().cloned())
            .with_name(shape.name().cloned())
            .with_description(shape.description().cloned())
            .with_group(shape.group().cloned())
            .with_message(shape.message().cloned());

        Ok(compiled_node_shape)
    }
}

impl IRNodeShape {
    pub fn register<RDF: BuildRDF>(
        &self,
        graph: &mut RDF,
        shapes_map: &HashMap<ShapeLabelIdx, IRShape>,
    ) -> Result<(), IRError> {
        let id: RDF::Subject = self.id.clone().try_into().unwrap_or_else(|_| unreachable!());
        graph
            .add_type(id.clone(), ShaclVocab::sh_node_shape())
            .map_err(|e| IRError::from_rdf_err::<RDF>("add type", e))?;

        if let Some(name) = &self.name {
            name.iter_literals().try_for_each(|lit| {
                graph
                    .add_triple::<_, _, RDF::Literal>(id.clone(), ShaclVocab::sh_name(), lit.into())
                    .map_err(IRError::add_triple::<RDF>)
            })?;
        }

        if let Some(description) = &self.description {
            description.iter_literals().try_for_each(|lit| {
                graph
                    .add_triple::<_, _, RDF::Literal>(id.clone(), ShaclVocab::sh_description(), lit.into())
                    .map_err(IRError::add_triple::<RDF>)
            })?;
        }

        for (position, component) in self.components.iter().enumerate() {
            self.annotations
                .register_component(position, component, &self.id, graph, shapes_map)?;
        }

        self.targets
            .iter()
            .try_for_each(|t| t.register(&self.id, graph, shapes_map))?;

        self.property_shapes.iter().try_for_each(|idx| {
            let ps = shapes_map.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;

            graph
                .add_triple(id.clone(), ShaclVocab::sh_property(), ps.id().clone())
                .map_err(IRError::add_triple::<RDF>)
        })?;

        if let Some(group) = &self.group {
            graph
                .add_triple(id.clone(), ShaclVocab::sh_group(), group.clone())
                .map_err(IRError::add_triple::<RDF>)?;
        }

        self.annotations
            .register_property_shapes(&self.property_shapes, &self.id, graph, shapes_map)?;
        self.conditions.register(&self.id, graph, shapes_map)?;

        if let Some(severity) = &self.severity {
            graph
                .add_triple::<_, _, IriS>(id.clone(), ShaclVocab::sh_severity(), severity.clone().into())
                .map_err(IRError::add_triple::<RDF>)?;
        }

        Ok(())
    }
}

impl IRNodeShape {
    pub fn add_edges(
        &self,
        idx: ShapeLabelIdx,
        dg: &mut DependencyGraph,
        posneg: PosNeg,
        ir: &IRSchema,
        cache: &mut HashSet<ShapeLabelIdx>,
    ) {
        self.conditions.add_edges(idx, dg, posneg, ir, cache);
        for expr in self.annotations.deactivated() {
            expr.add_edges(idx, dg, posneg, ir, cache);
        }

        for component in &self.components {
            component.add_edges(idx, dg, posneg, ir, cache);
        }

        for target in &self.targets {
            target.add_edges(idx, dg, posneg, ir, cache);
        }

        for prop_shape_idx in &self.property_shapes {
            if let Some(shape) = ir.get_shape_from_idx(prop_shape_idx) {
                dg.add_edge(idx, *prop_shape_idx, posneg);
                if !cache.contains(prop_shape_idx) {
                    cache.insert(*prop_shape_idx);
                    shape.add_edges(*prop_shape_idx, dg, posneg, ir, cache);
                }
            }
        }
    }
}

impl Display for IRNodeShape {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "NodeShape {}", self.id())?;
        if let Some(message) = self.message() {
            writeln!(f, " message: {message}")?;
        }
        if let Some(name) = self.name() {
            writeln!(f, " name: {name}")?;
        }
        if let Some(description) = self.description() {
            writeln!(f, " description: {description}")?;
        }

        if let Some(deactivated) = self.deactivated() {
            writeln!(f, " Deactivated: {deactivated}")?;
        }
        if !self.conditions.is_empty() {
            writeln!(f, " Conditions: {}", self.conditions)?;
        }
        write!(f, "{}", self.annotations)?;
        if self.severity() != &Severity::Violation {
            writeln!(f, " Severity: {}", self.severity())?;
        }
        if self.closed() {
            writeln!(f, " closed: {}", self.closed())?;
        }
        let mut components = self.components().iter().peekable();
        if components.peek().is_some() {
            writeln!(f, "Components:")?;
            for component in components {
                writeln!(f, " - {component}")?;
            }
        }
        let mut targets = self.targets().iter().peekable();
        if targets.peek().is_some() {
            writeln!(f, "Targets:")?;
            for target in targets {
                writeln!(f, " - {target}")?;
            }
        }
        let mut property_shapes = self.property_shapes().iter().peekable();
        if property_shapes.peek().is_some() {
            writeln!(
                f,
                " Property Shapes: [{}]",
                property_shapes.map(ToString::to_string).collect::<Vec<_>>().join(", ")
            )?;
        }
        Ok(())
    }
}

use crate::ast::{ASTPropertyShape, ASTSchema};
use crate::ir::Conditions;
use crate::ir::IRTarget;
use crate::ir::component::IRComponent;
use crate::ir::dg::{DependencyGraph, PosNeg};
use crate::ir::error::IRError;
use crate::ir::schema::IRSchema;
use crate::ir::shape::IRShape;
use crate::ir::shape_label_idx::ShapeLabelIdx;
use crate::ir::{IRNodeExpr, OrderValue, ReifierInfo};
use crate::types::{Annotations, ClosedInfo, MessageMap, Severity};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, NumericLiteral};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{BuildRDF, SHACLPath};
use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub struct IRPropertyShape {
    id: Object,
    path: SHACLPath,
    components: Vec<IRComponent>,
    targets: Vec<IRTarget>,
    property_shapes: Vec<ShapeLabelIdx>,
    conditions: Conditions,
    annotations: Annotations<IRNodeExpr>,
    closed_info: ClosedInfo,
    deactivated: Option<IRNodeExpr>,
    // SHACL 1.2: node expressions that add value nodes, for a predicate path only
    values: Option<IRNodeExpr>,
    default_value: Option<IRNodeExpr>,
    message: Option<MessageMap>,
    severity: Option<Severity>,

    name: Option<MessageMap>,
    description: Option<MessageMap>,
    order: Option<OrderValue>,
    group: Option<Object>,

    // SHACL 1.2: Reifier info is only present for property shapes
    reifier_info: Option<ReifierInfo>,
    // source_iri: Option<S::IRI>,
    // annotations: Vec<(S::IRI, S::Term)>,
}

impl IRPropertyShape {
    pub fn new(id: Object, path: SHACLPath, closed_info: ClosedInfo) -> Self {
        IRPropertyShape {
            id,
            path,
            components: Vec::new(),
            targets: Vec::new(),
            property_shapes: Vec::new(),
            conditions: Conditions::default(),
            annotations: Annotations::default(),
            closed_info,
            deactivated: None,
            values: None,
            default_value: None,
            message: None,
            severity: None,
            reifier_info: None,
            name: None,
            description: None,
            order: None,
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
    pub fn with_deactivated(mut self, deactivated: Option<IRNodeExpr>) -> Self {
        self.deactivated = deactivated;
        self
    }
    #[must_use]
    pub fn with_values(mut self, values: Option<IRNodeExpr>) -> Self {
        self.values = values;
        self
    }
    #[must_use]
    pub fn with_default_value(mut self, default_value: Option<IRNodeExpr>) -> Self {
        self.default_value = default_value;
        self
    }
    #[must_use]
    pub fn with_severity(mut self, severity: Option<Severity>) -> Self {
        self.severity = severity;
        self
    }
    #[must_use]
    pub fn with_reifier_info(mut self, reifier_info: Option<ReifierInfo>) -> Self {
        self.reifier_info = reifier_info;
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
    pub fn with_order(mut self, order: Option<OrderValue>) -> Self {
        self.order = order;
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

    pub fn closed(&self) -> bool {
        self.closed_info.is_closed()
    }

    pub fn reifier_info(&self) -> Option<&ReifierInfo> {
        self.reifier_info.as_ref()
    }

    pub fn allowed_properties(&self) -> HashSet<IriS> {
        self.closed_info.allowed_properties().unwrap_or_default()
    }

    pub fn path(&self) -> &SHACLPath {
        &self.path
    }

    pub fn deactivated(&self) -> Option<&IRNodeExpr> {
        self.deactivated.as_ref()
    }

    /// The `sh:values` expression, whose output nodes are value nodes too.
    pub fn values(&self) -> Option<&IRNodeExpr> {
        self.values.as_ref()
    }

    /// The `sh:defaultValue` expression, whose output nodes are the value nodes when there are no others.
    pub fn default_value(&self) -> Option<&IRNodeExpr> {
        self.default_value.as_ref()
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
            None => &Severity::Violation,
            Some(severity) => severity,
        }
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

    pub fn message(&self) -> Option<&MessageMap> {
        self.message.as_ref()
    }

    pub fn name(&self) -> Option<&MessageMap> {
        self.name.as_ref()
    }

    pub fn description(&self) -> Option<&MessageMap> {
        self.description.as_ref()
    }

    pub fn order(&self) -> Option<&OrderValue> {
        self.order.as_ref()
    }

    pub fn group(&self) -> Option<&Object> {
        self.group.as_ref()
    }
}

impl IRPropertyShape {
    pub fn compile(shape: &ASTPropertyShape, ast: &ASTSchema, ir: &mut IRSchema) -> Result<Self, IRError> {
        let mut compiled_components = Vec::new();
        for component in shape.components() {
            let component = IRComponent::compile(component, ast, ir)?;
            compiled_components.push(component);
        }

        let mut compiled_prop_shapes = Vec::new();
        for prop_shape in shape.property_shapes() {
            let idx = ir.register_shape(prop_shape, None, ast)?;
            compiled_prop_shapes.push(idx);
        }

        let closed_info = shape.get_closed_info(ast)?;

        let reifier_info = ReifierInfo::get_reifier_info(shape, ast, ir)?;

        let compiled_targets = shape
            .targets()
            .iter()
            .map(|target| IRTarget::compile(target, ast, ir))
            .collect::<Result<Vec<_>, _>>()?;

        let deactivated = shape
            .is_deactivated()
            .map(|ne| IRNodeExpr::compile(ne, ast, ir))
            .transpose()?;

        if (shape.values().is_some() || shape.default_value().is_some())
            && !matches!(shape.path(), SHACLPath::Predicate { .. })
        {
            return Err(IRError::ValuesNeedPredicatePath {
                shape: Box::new(shape.id().clone()),
                path: Box::new(shape.path().clone()),
            });
        }
        let values = shape.values().map(|ne| IRNodeExpr::compile(ne, ast, ir)).transpose()?;
        let default_value = shape
            .default_value()
            .map(|ne| IRNodeExpr::compile(ne, ast, ir))
            .transpose()?;

        let compiled_prop_shape = IRPropertyShape::new(shape.id().clone(), shape.path().to_owned(), closed_info)
            .with_components(compiled_components)
            .with_targets(compiled_targets)
            .with_property_shapes(compiled_prop_shapes)
            .with_deactivated(deactivated)
            .with_values(values)
            .with_default_value(default_value)
            .with_annotations(shape.annotations().compile(ast, ir)?)
            .with_conditions(Conditions::compile(shape.conditions(), ast, ir)?)
            .with_severity(shape.severity().cloned())
            .with_reifier_info(reifier_info)
            .with_name(shape.name().cloned())
            .with_description(shape.description().cloned())
            .with_order(shape.order().cloned())
            .with_group(shape.group().cloned())
            .with_message(shape.message().cloned());

        Ok(compiled_prop_shape)
    }
}

impl IRPropertyShape {
    // Register the property shape in the RDF graph
    // This is used for serializing the IR back to RDF
    pub fn register<RDF: BuildRDF>(
        &self,
        graph: &mut RDF,
        shapes_map: &HashMap<ShapeLabelIdx, IRShape>,
    ) -> Result<(), IRError> {
        let id: RDF::Subject = self.id.clone().try_into().unwrap_or_else(|_| unreachable!());
        graph
            .add_type(id.clone(), ShaclVocab::sh_property_shape())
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

        if let Some(order) = &self.order {
            let lit: RDF::Literal = match order {
                OrderValue::Integer(i) => (*i).into(),
                OrderValue::Decimal(d) => {
                    let decimal_literal = ConcreteLiteral::NumericLiteral(NumericLiteral::Decimal(*d));
                    let literal: RDF::Literal = <ConcreteLiteral as Into<RDF::Literal>>::into(decimal_literal);
                    literal
                },
            };

            graph
                .add_triple(id.clone(), ShaclVocab::sh_order(), lit)
                .map_err(IRError::add_triple::<RDF>)?;
        }

        if let Some(group) = &self.group {
            graph
                .add_triple(id.clone(), ShaclVocab::sh_group(), group.clone())
                .map_err(IRError::add_triple::<RDF>)?;
        }

        let path = graph
            .add_shacl_path(&self.path)
            .map_err(|e| IRError::from_rdf_err::<RDF>("add path", e))?;
        graph
            .add_triple(id.clone(), ShaclVocab::sh_path(), path)
            .map_err(IRError::add_triple::<RDF>)?;

        for (property, expr) in [
            (ShaclVocab::sh_values(), &self.values),
            (ShaclVocab::sh_default_value(), &self.default_value),
        ] {
            if let Some(expr) = expr {
                let value = expr.register(graph, shapes_map)?;
                graph
                    .add_triple(id.clone(), property, value)
                    .map_err(IRError::add_triple::<RDF>)?;
            }
        }

        for (position, component) in self.components.iter().enumerate() {
            self.annotations
                .register_component(position, component, &self.id, graph, shapes_map)?;
        }

        self.targets
            .iter()
            .try_for_each(|target| target.register(&self.id, graph, shapes_map))?;

        self.property_shapes.iter().try_for_each(|idx| {
            let ps = shapes_map.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;
            graph
                .add_triple(id.clone(), ShaclVocab::sh_property(), ps.id().clone())
                .map_err(IRError::add_triple::<RDF>)
        })?;

        if let Some(reifier_info) = &self.reifier_info {
            for idx in reifier_info.reifier_shape() {
                let shape = shapes_map.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;
                graph
                    .add_triple(id.clone(), ShaclVocab::sh_reifier_shape(), shape.id().clone())
                    .map_err(IRError::add_triple::<RDF>)?;
            }
            if reifier_info.reification_required() {
                let required: RDF::Literal = true.into();
                graph
                    .add_triple(id.clone(), ShaclVocab::sh_reification_required(), required)
                    .map_err(IRError::add_triple::<RDF>)?;
            }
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

impl IRPropertyShape {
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

        for expr in self.values.iter().chain(&self.default_value) {
            expr.add_edges(idx, dg, posneg, ir, cache);
        }

        // A reifier that does not conform to a sh:reifierShape fails the shape, as in sh:node
        let reifier_shapes = self.reifier_info.iter().flat_map(ReifierInfo::reifier_shape);
        for shape_idx in self.property_shapes.iter().chain(reifier_shapes) {
            if let Some(shape) = ir.get_shape_from_idx(shape_idx) {
                dg.add_edge(idx, *shape_idx, posneg);
                if !cache.contains(shape_idx) {
                    cache.insert(*shape_idx);
                    shape.add_edges(*shape_idx, dg, posneg, ir, cache);
                }
            }
        }
    }
}

impl Display for IRPropertyShape {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "PropertyShape {}", self.id())?;
        writeln!(f, " path: {}", self.path())?;
        if let Some(reifier_info) = self.reifier_info() {
            writeln!(
                f,
                " reifier info: reification required: {}, reifier shapes: [{}]",
                reifier_info.reification_required(),
                reifier_info
                    .reifier_shape()
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )?;
        }
        if let Some(message) = self.message() {
            writeln!(f, " message: {message}")?;
        }
        if let Some(name) = self.name() {
            writeln!(f, " name: {name}")?;
        }
        if let Some(description) = self.description() {
            writeln!(f, " description: {description}")?;
        }
        if let Some(order) = self.order() {
            writeln!(f, " order: {order}")?;
        }

        if let Some(deactivated) = self.deactivated() {
            writeln!(f, " Deactivated: {deactivated}")?;
        }
        if let Some(values) = self.values() {
            writeln!(f, " values: {values}")?;
        }
        if let Some(default_value) = self.default_value() {
            writeln!(f, " default value: {default_value}")?;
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

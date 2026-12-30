use crate::ast::ASTTarget;
use crate::ast::error::ASTError;
use crate::ast::node_expr::ASTNodeExpr;
use crate::ast::reifier_info::ReifierInfo;
use crate::ast::{ASTComponent, ASTSchema, defined_properties_for};
use crate::ir::OrderValue;
use crate::types::{Annotations, ClosedInfo, MessageMap, Severity};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::term::Object;
use std::collections::HashSet;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ASTPropertyShape {
    id: Object,
    path: SHACLPath,
    components: Vec<ASTComponent>,
    targets: Vec<ASTTarget>,
    property_shapes: Vec<Object>,
    conditions: Vec<Object>,
    annotations: Annotations<ASTNodeExpr>,
    reifier_info: Option<ReifierInfo>,
    closed: bool,
    // ignored_properties: Vec<IriRef>,
    message: Option<MessageMap>,
    severity: Option<Severity>,
    name: Option<MessageMap>,
    description: Option<MessageMap>,
    order: Option<OrderValue>,
    group: Option<Object>,
    // source_iri: Option<IriRef>,
    // annotations: Vec<(IriRef, RDFNode)>
    /// `sh:values`, which needs a predicate path.
    values: Option<ASTNodeExpr>,
    /// `sh:defaultValue`, which needs a predicate path.
    default_value: Option<ASTNodeExpr>,
}

impl ASTPropertyShape {
    pub fn new(id: Object, path: SHACLPath) -> Self {
        ASTPropertyShape {
            id,
            path,
            components: Vec::new(),
            targets: Vec::new(),
            property_shapes: Vec::new(),
            conditions: Vec::new(),
            annotations: Annotations::default(),
            closed: false,
            message: None,
            severity: None,
            name: None,
            description: None,
            order: None,
            group: None,
            reifier_info: None,
            default_value: None,
            values: None,
        }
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

    pub fn reifier_info(&self) -> Option<&ReifierInfo> {
        self.reifier_info.as_ref()
    }

    #[must_use]
    pub fn with_reifier_shape(mut self, reifier_info: Option<ReifierInfo>) -> Self {
        self.reifier_info = reifier_info;
        self
    }

    #[must_use]
    pub fn with_severity(mut self, severity: Option<Severity>) -> Self {
        self.severity = severity;
        self
    }

    #[must_use]
    pub fn with_targets(mut self, targets: Vec<ASTTarget>) -> Self {
        self.targets = targets;
        self
    }

    #[must_use]
    pub fn with_property_shapes(mut self, property_shape: Vec<Object>) -> Self {
        self.property_shapes = property_shape;
        self
    }

    #[must_use]
    pub fn with_components(mut self, components: Vec<ASTComponent>) -> Self {
        self.components = components;
        self
    }

    #[must_use]
    pub fn with_closed(mut self, closed: bool) -> Self {
        self.closed = closed;
        self
    }

    #[must_use]
    pub fn with_message(mut self, message: Option<MessageMap>) -> Self {
        self.message = message;
        self
    }

    #[must_use]
    pub fn with_values(mut self, values: Option<ASTNodeExpr>) -> Self {
        self.values = values;
        self
    }

    #[must_use]
    pub fn with_default_value(mut self, default_value: Option<ASTNodeExpr>) -> Self {
        self.default_value = default_value;
        self
    }

    pub fn values(&self) -> Option<&ASTNodeExpr> {
        self.values.as_ref()
    }

    pub fn default_value(&self) -> Option<&ASTNodeExpr> {
        self.default_value.as_ref()
    }

    #[must_use]
    pub fn with_annotations(mut self, annotations: Annotations<ASTNodeExpr>) -> Self {
        self.annotations = annotations;
        self
    }

    #[must_use]
    pub fn with_conditions(mut self, conditions: Vec<Object>) -> Self {
        self.conditions = conditions;
        self
    }

    pub fn id(&self) -> &Object {
        &self.id
    }

    pub fn path(&self) -> &SHACLPath {
        &self.path
    }

    pub fn name(&self) -> Option<&MessageMap> {
        self.name.as_ref()
    }

    pub fn description(&self) -> Option<&MessageMap> {
        self.description.as_ref()
    }

    pub fn is_closed(&self) -> &bool {
        &self.closed
    }

    pub fn is_deactivated(&self) -> Option<&ASTNodeExpr> {
        for component in &self.components {
            if let ASTComponent::Deactivated(ne) = component {
                return Some(ne);
            }
        }
        None
    }

    pub fn severity(&self) -> Option<&Severity> {
        self.severity.as_ref()
    }

    pub fn components(&self) -> &Vec<ASTComponent> {
        &self.components
    }

    pub fn targets(&self) -> &Vec<ASTTarget> {
        &self.targets
    }

    /// The severity, the message and `sh:deactivated` in the reifiers of the constraints.
    pub fn annotations(&self) -> &Annotations<ASTNodeExpr> {
        &self.annotations
    }

    /// The shapes of `sh:condition`, which a focus node conforms to before this shape applies to it.
    pub fn conditions(&self) -> &[Object] {
        &self.conditions
    }

    pub fn property_shapes(&self) -> &Vec<Object> {
        &self.property_shapes
    }

    pub fn order(&self) -> Option<&OrderValue> {
        self.order.as_ref()
    }

    pub fn group(&self) -> Option<&Object> {
        self.group.as_ref()
    }

    pub fn message(&self) -> Option<&MessageMap> {
        self.message.as_ref()
    }

    fn closed_component(&self) -> (bool, HashSet<IriS>) {
        for component in &self.components {
            if let ASTComponent::Closed {
                is_closed,
                ignored_properties,
                ..
            } = component
            {
                return (*is_closed, ignored_properties.clone());
            }
        }
        (false, HashSet::new())
    }

    pub fn get_closed_info(&self, ast: &ASTSchema) -> Result<ClosedInfo, ASTError> {
        let (is_closed, ignored_properties) = self.closed_component();
        if is_closed {
            let defined_properties = defined_properties_for(self.property_shapes(), ast)?;
            Ok(ClosedInfo::Yes {
                ignored_properties,
                defined_properties,
            })
        } else {
            Ok(ClosedInfo::No)
        }
    }
}

impl Display for ASTPropertyShape {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(severity) = self.severity() {
            write!(f, "{severity} ")?;
        }
        writeln!(f, "{{")?;
        writeln!(f, "\tPropertyShape")?;
        writeln!(f, "\tpath: {}", self.path)?;
        for condition in &self.conditions {
            writeln!(f, "\tcondition: {condition}")?
        }
        for target in self.targets.iter() {
            writeln!(f, "\t{target}")?
        }
        if self.closed {
            writeln!(f, "\tclosed: {}", self.closed)?
        }
        for property in self.property_shapes.iter() {
            writeln!(f, "\tProperty {property}")?
        }
        for reifier in self.reifier_info.iter() {
            writeln!(f, "\tReifierInfo {reifier}")?
        }
        for message in self.message.iter() {
            writeln!(f, "\tMessage {message}")?
        }

        for component in self.components.iter() {
            writeln!(f, "\t{component}")?
        }
        if let Some(v) = &self.values {
            writeln!(f, "\tvalues: {v}")?;
        }
        if let Some(v) = &self.default_value {
            writeln!(f, "\tdefault value: {v}")?;
        }
        write!(f, "}}")
    }
}

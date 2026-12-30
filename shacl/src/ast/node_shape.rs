use crate::ast::ASTTarget;
use crate::ast::error::ASTError;
use crate::ast::node_expr::ASTNodeExpr;
use crate::ast::{ASTComponent, ASTSchema, defined_properties_for};
use crate::types::{Annotations, ClosedInfo, MessageMap, Severity};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use std::collections::HashSet;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ASTNodeShape {
    id: Object,
    components: Vec<ASTComponent>,
    targets: Vec<ASTTarget>,
    property_shapes: Vec<Object>,
    conditions: Vec<Object>,
    annotations: Annotations<ASTNodeExpr>,
    // closed: bool,
    // ignored_properties: Vec<IriRef>,
    message: Option<MessageMap>,
    severity: Option<Severity>,
    name: Option<MessageMap>,
    description: Option<MessageMap>,
    group: Option<Object>,
    // source_iri: Option<IriRef>,
}

impl ASTNodeShape {
    pub fn new(id: Object) -> Self {
        ASTNodeShape {
            id,
            components: Vec::new(),
            targets: Vec::new(),
            property_shapes: Vec::new(),
            conditions: Vec::new(),
            annotations: Annotations::default(),
            message: None,
            severity: None,
            name: None,
            description: None,
            group: None,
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
    pub fn with_targets(mut self, targets: Vec<ASTTarget>) -> Self {
        self.targets = targets;
        self
    }

    #[must_use]
    pub fn with_severity(mut self, severity: Option<Severity>) -> Self {
        self.severity = severity;
        self
    }

    #[must_use]
    pub fn with_property_shapes(mut self, property_shapes: Vec<Object>) -> Self {
        self.property_shapes = property_shapes;
        self
    }

    #[must_use]
    pub fn with_components(mut self, components: Vec<ASTComponent>) -> Self {
        self.components = components;
        self
    }

    #[must_use]
    pub fn with_message(mut self, message: Option<MessageMap>) -> Self {
        self.message = message;
        self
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

    pub fn name(&self) -> Option<&MessageMap> {
        self.name.as_ref()
    }

    pub fn description(&self) -> Option<&MessageMap> {
        self.description.as_ref()
    }

    pub fn message(&self) -> Option<&MessageMap> {
        self.message.as_ref()
    }

    pub fn is_deactivated(&self) -> Option<&ASTNodeExpr> {
        for component in &self.components {
            if let ASTComponent::Deactivated(expr) = component {
                return Some(expr);
            }
        }
        None
    }

    fn closed_component(&self) -> (bool, HashSet<IriS>) {
        for component in self.components() {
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

    pub fn group(&self) -> Option<&Object> {
        self.group.as_ref()
    }
}

impl Display for ASTNodeShape {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(severity) = self.severity() {
            write!(f, "{severity} ")?;
        }
        writeln!(f, "{{")?;
        for condition in &self.conditions {
            writeln!(f, "\tcondition: {condition}")?
        }
        for target in self.targets.iter() {
            writeln!(f, "\t{target}")?
        }
        for prop in self.property_shapes().iter() {
            writeln!(f, "\t{prop}")?
        }
        for component in self.components().iter() {
            writeln!(f, "\t{component}")?
        }
        writeln!(f, "}}")
    }
}

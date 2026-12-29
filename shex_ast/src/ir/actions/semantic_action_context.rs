use rbe::Context;
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::ir::actions::semantic_actions_registry::SemanticActionsRegistry;
use crate::{Node, Pred, ShapeLabelIdx};

/// Context passed to semantic actions when they are executed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SemanticActionContext {
    subject: Option<Node>,
    predicate: Option<Pred>,
    object: Option<Node>,

    /// The node the semantic action's condition is being evaluated against:
    /// the focus node for a node constraint, the value for a triple constraint.
    node: Option<Node>,

    /// The reifiers of the triple, each one with the shapes of the reifier blocks that it
    /// conforms to. Only for the triples that need them.
    #[serde(skip)]
    reifiers: Option<Arc<[(Node, Vec<ShapeLabelIdx>)]>>,

    #[serde(skip)]
    registry: Option<Arc<SemanticActionsRegistry>>,
}

impl SemanticActionContext {
    pub fn new_start_act_context() -> Self {
        SemanticActionContext {
            subject: None,
            predicate: None,
            object: None,
            node: None,
            reifiers: None,
            registry: None,
        }
    }
    pub fn s(&self) -> Option<Node> {
        self.subject.clone()
    }

    pub fn p(&self) -> Option<Pred> {
        self.predicate.clone()
    }

    pub fn o(&self) -> Option<Node> {
        self.object.clone()
    }

    pub fn n(&self) -> Option<Node> {
        self.node.clone()
    }

    #[must_use]
    pub fn with_node(mut self, node: Node) -> Self {
        self.node = Some(node);
        self
    }

    pub fn triple(subject: &Node, predicate: &Pred, object: &Node) -> Self {
        SemanticActionContext {
            subject: Some(subject.clone()),
            predicate: Some(predicate.clone()),
            object: Some(object.clone()),
            node: None,
            reifiers: None,
            registry: None,
        }
    }

    pub fn subject(subject: &Node) -> Self {
        SemanticActionContext {
            subject: Some(subject.clone()),
            predicate: None,
            object: None,
            node: None,
            reifiers: None,
            registry: None,
        }
    }

    pub fn object(object: &Node) -> Self {
        SemanticActionContext {
            subject: None,
            predicate: None,
            object: Some(object.clone()),
            node: None,
            reifiers: None,
            registry: None,
        }
    }

    pub fn predicate(predicate: &Pred) -> Self {
        SemanticActionContext {
            subject: None,
            predicate: Some(predicate.clone()),
            object: None,
            node: None,
            reifiers: None,
            registry: None,
        }
    }

    #[must_use]
    pub fn with_subject(mut self, subject: Node) -> Self {
        self.subject = Some(subject);
        self
    }

    #[must_use]
    pub fn with_predicate(mut self, predicate: Pred) -> Self {
        self.predicate = Some(predicate);
        self
    }

    #[must_use]
    pub fn with_object(mut self, object: Node) -> Self {
        self.object = Some(object);
        self
    }

    #[must_use]
    pub fn with_registry(mut self, registry: Arc<SemanticActionsRegistry>) -> Self {
        self.registry = Some(registry);
        self
    }

    #[must_use]
    pub fn with_reifiers(mut self, reifiers: Vec<(Node, Vec<ShapeLabelIdx>)>) -> Self {
        self.reifiers = Some(reifiers.into());
        self
    }

    pub fn reifiers(&self) -> &[(Node, Vec<ShapeLabelIdx>)] {
        self.reifiers.as_deref().unwrap_or_default()
    }

    pub fn registry(&self) -> Option<&SemanticActionsRegistry> {
        self.registry.as_deref()
    }
}

impl PartialEq for SemanticActionContext {
    fn eq(&self, other: &Self) -> bool {
        self.subject == other.subject && self.predicate == other.predicate && self.object == other.object
    }
}

impl Eq for SemanticActionContext {}

impl Hash for SemanticActionContext {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.subject.hash(state);
        self.predicate.hash(state);
        self.object.hash(state);
    }
}

impl Context for SemanticActionContext {}

impl Display for SemanticActionContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Context {{ subject: {:?}, predicate: {:?}, object: {:?} }}",
            self.subject, self.predicate, self.object
        )
    }
}

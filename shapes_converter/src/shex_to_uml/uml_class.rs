use std::collections::HashSet;

use super::{Name, NodeId, UmlEntry, ValueConstraint};

#[derive(Debug, PartialEq, Clone)]

pub struct UmlClass {
    name: Name,
    entries: Vec<UmlEntry>,
    extends: HashSet<NodeId>,
    constraint: Option<Box<ValueConstraint>>,
}

impl UmlClass {
    pub fn new(name: Name) -> UmlClass {
        UmlClass {
            name,
            entries: Vec::new(),
            extends: HashSet::new(),
            constraint: None,
        }
    }

    pub fn add_entry(&mut self, entry: UmlEntry) {
        self.entries.push(entry)
    }

    pub fn add_extends(&mut self, node: &NodeId) {
        self.extends.insert(*node);
    }

    /// What the nodes with this shape must satisfy, apart from the entries.
    pub fn set_constraint(&mut self, constraint: ValueConstraint) {
        self.constraint = Some(Box::new(constraint));
    }

    pub fn constraint(&self) -> Option<&ValueConstraint> {
        self.constraint.as_deref()
    }

    pub fn name(&self) -> String {
        self.name.name()
    }

    pub fn label(&self) -> Option<String> {
        self.name.label()
    }

    pub fn href(&self) -> Option<String> {
        self.name.href()
    }

    pub fn entries(&self) -> impl Iterator<Item = &UmlEntry> {
        self.entries.iter()
    }
}

use rudof_rdf::rdf_core::term::Object;
use std::collections::{BTreeMap, BTreeSet};

/// The classes that a shapes graph declares, and their `rdfs:subClassOf` triples.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassHierarchy {
    classes: BTreeSet<Object>,
    superclasses: BTreeMap<Object, BTreeSet<Object>>,
}

impl ClassHierarchy {
    pub fn new(classes: BTreeSet<Object>, superclasses: BTreeMap<Object, BTreeSet<Object>>) -> Self {
        ClassHierarchy { classes, superclasses }
    }

    /// The instances of `rdfs:Class` in the shapes graph.
    pub fn classes(&self) -> impl Iterator<Item = &Object> {
        self.classes.iter()
    }

    pub fn is_class(&self, node: &Object) -> bool {
        self.classes.contains(node)
    }

    /// The direct superclasses of a class.
    pub fn superclasses(&self, class: &Object) -> impl Iterator<Item = &Object> {
        self.superclasses.get(class).into_iter().flatten()
    }

    /// The pairs of a class and a direct superclass.
    pub fn subclass_pairs(&self) -> impl Iterator<Item = (&Object, &Object)> {
        let pairs = self.superclasses.iter();
        pairs.flat_map(|(class, superclasses)| superclasses.iter().map(move |superclass| (class, superclass)))
    }
}

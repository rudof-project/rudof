use crate::types::{MessageMap, Severity};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use std::collections::BTreeMap;

/// What a reifier says about a triple `shape parameter value`, as in `sh:minCount 1 {| sh:severity sh:Info |}`.
///
/// `E` is the type of the node expressions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation<E> {
    /// The parameter of the annotated triple.
    pub parameter: IriS,
    pub severity: Option<Severity>,
    pub message: Option<MessageMap>,
    /// The constraint does not apply to the focus nodes for which it is `true`.
    pub deactivated: Option<E>,
}

impl<E> Annotation<E> {
    /// Whether the annotation is about only one of the components of a constraint.
    pub(crate) fn is_partial(&self) -> bool {
        matches!(
            self.parameter.as_str(),
            ShaclVocab::SH_QUALIFIED_MIN_COUNT | ShaclVocab::SH_QUALIFIED_MAX_COUNT
        )
    }

    /// Whether the annotation is about the results of `component`. The IR has only one constraint for
    /// `sh:qualifiedMinCount` and `sh:qualifiedMaxCount`, which are two components in SHACL.
    pub(crate) fn applies_to(&self, component: &Object) -> bool {
        match self.parameter.as_str() {
            ShaclVocab::SH_QUALIFIED_MIN_COUNT => {
                *component == Object::iri(ShaclVocab::sh_qualified_min_count_constraint_component())
            },
            ShaclVocab::SH_QUALIFIED_MAX_COUNT => {
                *component == Object::iri(ShaclVocab::sh_qualified_max_count_constraint_component())
            },
            _ => true,
        }
    }
}

/// The annotations of the constraints of a shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotations<E> {
    /// By the position of the component in the shape.
    pub(crate) components: BTreeMap<usize, Vec<Annotation<E>>>,
    /// The `sh:deactivated` of the values of `sh:property`, by their position in the shape.
    pub(crate) property_shapes: BTreeMap<usize, E>,
}

impl<E> Default for Annotations<E> {
    fn default() -> Self {
        Annotations {
            components: BTreeMap::new(),
            property_shapes: BTreeMap::new(),
        }
    }
}

impl<E> Annotations<E> {
    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.property_shapes.is_empty()
    }

    /// The annotations of the component at `position` in the shape.
    pub fn of_component(&self, position: usize) -> &[Annotation<E>] {
        self.components.get(&position).map_or(&[], Vec::as_slice)
    }

    /// The `sh:deactivated` of the value of `sh:property` at `position` in the shape.
    pub fn of_property_shape(&self, position: usize) -> Option<&E> {
        self.property_shapes.get(&position)
    }

    /// The node expressions of `sh:deactivated`.
    pub fn deactivated(&self) -> impl Iterator<Item = &E> {
        let of_components = self
            .components
            .values()
            .flatten()
            .filter_map(|a| a.deactivated.as_ref());
        of_components.chain(self.property_shapes.values())
    }
}

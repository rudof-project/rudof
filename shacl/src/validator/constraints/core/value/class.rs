use crate::error::ValidationError;
use crate::ir::components::Class;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::types::MessageMap;
use crate::validator::constraints::{NativeValidator, validate_with};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use crate::validator::report::{Evidence, ValidationResult};
use rudof_rdf::rdf_core::term::Term;
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfsVocab};
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::collections::HashSet;
#[cfg(feature = "sparql")]
use std::fmt::Debug;

#[cfg(feature = "sparql")]
use crate::validator::constraints::{BasicSparqlValidator, object_as_sparql, term_as_sparql};
#[cfg(feature = "sparql")]
use indoc::formatdoc;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Object;

impl<S: NeighsRDF + 'static> NativeValidator<S> for Class {
    fn validate_native(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let classes: Vec<_> = self.classes().iter().map(S::object_as_term).collect();
        let class_fn = |vn: &S::Term| vn.is_literal() || !is_shacl_instance(store, vn, &classes);

        validate_with(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            class_fn,
            &class_message(self),
            maybe_path,
        )
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for Class {
    fn validate_sparql(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let Some(classes_sparql) = self.classes().iter().map(object_as_sparql).collect::<Option<Vec<_>>>() else {
            return Ok(ValidationOutcome::new());
        };
        let classes: Vec<_> = self.classes().iter().map(S::object_as_term).collect();
        let component_obj = Object::iri(component.into());
        let msg = class_message(self);
        let mut outcome = ValidationOutcome::new();

        for (focus, vns) in value_nodes.iter() {
            let focus_obj = S::term_as_object(focus)?;
            for vn in vns.iter() {
                let conforms = if vn.is_literal() {
                    false
                } else if vn.is_blank_node() {
                    is_shacl_instance(store, vn, &classes)
                } else {
                    let vn_sparql = term_as_sparql::<S>(vn).unwrap_or_default();
                    let patterns = classes_sparql
                        .iter()
                        .map(|class| format!("{{ {vn_sparql} rdf:type/rdfs:subClassOf* {class} }}"));
                    let patterns = patterns.collect::<Vec<_>>().join(" UNION ");
                    let query = formatdoc! {"
                        PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                        PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
                        ASK {{ {patterns} }}
                    "};
                    store.query_ask(&query).map_err(ValidationError::ask_query_error::<S>)?
                };

                let value = S::term_as_object(vn).ok();
                if conforms {
                    let ev = Evidence::new(focus_obj.clone(), component_obj.clone())
                        .with_source(Some(shape.id().clone()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_evidence(ev);
                } else {
                    let vr = ValidationResult::new(focus_obj.clone(), component_obj.clone(), shape.severity().clone())
                        .with_source(Some(shape.id().clone()))
                        .with_message(MessageMap::from(msg.as_str()))
                        .with_path(maybe_path.cloned())
                        .with_value(value);
                    outcome.push_violation(vr);
                }
            }
        }

        Ok(outcome)
    }
}

fn class_message(class: &Class) -> String {
    let classes: Vec<_> = class.classes().iter().map(ToString::to_string).collect();
    format!("Class constraint not satisfied for class {}", classes.join(" or "))
}

/// Whether `node` is a SHACL instance of one of the `classes`: whether it has
/// `rdf:type/rdfs:subClassOf*` one of them, at any depth of `rdfs:subClassOf`.
fn is_shacl_instance<S: NeighsRDF>(store: &S, node: &S::Term, classes: &[S::Term]) -> bool {
    let rdf_type: S::IRI = RdfVocab::rdf_type().into();
    let types = store.objects_for(node, &rdf_type).unwrap_or_default();
    has_superclass(store, types, classes)
}

/// Whether one of the `nodes` is one of the `classes`, or a subclass at any depth.
pub(in crate::validator::constraints::core) fn has_superclass<S: NeighsRDF>(
    store: &S,
    nodes: HashSet<S::Term>,
    classes: &[S::Term],
) -> bool {
    let subclass_of: S::IRI = RdfsVocab::rdfs_subclass_of_str().into();

    let mut seen = nodes;
    let mut pending: Vec<S::Term> = seen.iter().cloned().collect();

    while let Some(current) = pending.pop() {
        if classes.contains(&current) {
            return true;
        }
        for superclass in store.objects_for(&current, &subclass_of).unwrap_or_default() {
            if seen.insert(superclass.clone()) {
                pending.push(superclass);
            }
        }
    }
    false
}

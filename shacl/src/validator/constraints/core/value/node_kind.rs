use crate::error::ValidationError;
use crate::ir::components::Nodekind;
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::types::NodeKind;
use crate::validator::constraints::{NativeValidator, validate_with};
use crate::validator::engine::Engine;
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
use rudof_rdf::rdf_core::term::Term;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

#[cfg(feature = "sparql")]
use crate::validator::constraints::{BasicSparqlValidator, term_as_sparql, validate_ask_with_opt};
#[cfg(feature = "sparql")]
use indoc::formatdoc;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;

fn has_node_kind<T: Term>(node: &T, kind: &NodeKind) -> bool {
    match kind {
        NodeKind::Iri => node.is_iri(),
        NodeKind::Lit => node.is_literal(),
        NodeKind::BNode => node.is_blank_node(),
        NodeKind::BNodeOrIri => node.is_blank_node() || node.is_iri(),
        NodeKind::BNodeOrLit => node.is_blank_node() || node.is_literal(),
        NodeKind::IriOrLit => node.is_iri() || node.is_literal(),
        NodeKind::TripleTerm => node.is_triple(),
    }
}

fn node_kind_message(node_kind: &Nodekind) -> String {
    let kinds: Vec<_> = node_kind.node_kinds().iter().map(ToString::to_string).collect();
    format!(
        "NodeKind constraint not satisfied. Expected node kind: {}",
        kinds.join(" or ")
    )
}

impl<S: NeighsRDF + Debug + 'static> NativeValidator<S> for Nodekind {
    fn validate_native(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        _: &S,
        _: &mut dyn Engine<S>,
        value_nodes: &ValueNodes<S>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        let nk_fn = |vn: &S::Term| !self.node_kinds().iter().any(|kind| has_node_kind(vn, kind));

        validate_with(
            component,
            shape,
            value_nodes,
            ValueNodeIteration,
            nk_fn,
            &node_kind_message(self),
            maybe_path,
        )
    }
}

#[cfg(feature = "sparql")]
impl<S: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<S> for Nodekind {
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
        let allows = |kinds: &[NodeKind]| self.node_kinds().iter().any(|kind| kinds.contains(kind));
        let allowed_iri = allows(&[NodeKind::Iri, NodeKind::BNodeOrIri, NodeKind::IriOrLit]);
        let allowed_bnode = allows(&[NodeKind::BNode, NodeKind::BNodeOrIri, NodeKind::BNodeOrLit]);
        let allowed_lit = allows(&[NodeKind::Lit, NodeKind::IriOrLit, NodeKind::BNodeOrLit]);

        let query_fn = |vn: &S::Term| -> Option<String> {
            if vn.is_blank_node() {
                let asserted = if allowed_bnode { "true" } else { "false" };
                return Some(format!("ASK {{ FILTER({asserted}) }}"));
            }
            if vn.is_triple() {
                // A query of SPARQL 1.1 cannot have a triple term
                let is_expected = allows(&[NodeKind::TripleTerm]);
                return Some(format!("ASK {{ FILTER({is_expected}) }}"));
            }
            let vn_sparql = term_as_sparql::<S>(vn)?;
            let test = if vn.is_iri() {
                if allowed_iri {
                    format!("isIRI({vn_sparql})")
                } else {
                    "false".to_owned()
                }
            } else if vn.is_literal() {
                if allowed_lit {
                    format!("isLiteral({vn_sparql})")
                } else {
                    "false".to_owned()
                }
            } else {
                "false".to_owned()
            };
            Some(formatdoc! {"
                ASK {{ FILTER({test}) }}
            "})
        };

        validate_ask_with_opt(
            component,
            shape,
            store,
            value_nodes,
            query_fn,
            &node_kind_message(self),
            maybe_path,
        )
    }
}

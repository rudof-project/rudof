use crate::error::ValidationError;
use crate::ir::components::BasicSparql;
#[cfg(feature = "sparql")]
use crate::ir::components::with_prefixes;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
use crate::validator::constraints::NativeValidator;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::select::validate_select;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::{inject_values_into_where, path_to_sparql};
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use prefixmap::PrefixMap;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::{QueryRDF, QuerySolutions};
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::term::Term;
use rudof_rdf::rdf_core::{NeighsRDF, SHACLPath};
use std::fmt::Debug;

impl<RDF: NeighsRDF + Debug + 'static> NativeValidator<RDF> for BasicSparql {
    fn validate_native(
        &self,
        _: &IRComponent,
        _: &IRShape,
        _: &RDF,
        _: &mut dyn Engine<RDF>,
        _: &ValueNodes<RDF>,
        _: Option<&IRShape>,
        _: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        // Silently skip since sh:sparql requires a SPARQL engine
        Ok(ValidationOutcome::new())
    }
}

#[cfg(feature = "sparql")]
impl<RDF: QueryRDF + NeighsRDF + Debug + 'static> BasicSparqlValidator<RDF> for BasicSparql {
    fn validate_sparql(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &RDF,
        _: &mut dyn Engine<RDF>,
        value_nodes: &ValueNodes<RDF>,
        _: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        _: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError> {
        if self.deactivated() == Some(true) {
            return Ok(ValidationOutcome::new());
        }

        // Substitute $PATH placeholder if this is a property shape
        let path_str = maybe_path.map(path_to_sparql).unwrap_or_default();
        let select = self.select().replace("$PATH", &path_str);

        validate_select(
            component,
            shape,
            value_nodes,
            maybe_path,
            |focus_node| select_for_focus(store, &select, self.prefixes(), focus_node),
            |resolve| self.message().map(|m| m.interpolate(resolve)).unwrap_or_default(),
        )
    }
}

/// Runs `select` with `?this` pre-bound to `focus_node`.
///
/// A `VALUES` clause binds IRIs and literals. SPARQL has no syntax for a given blank node, so
/// blank nodes need a store that pre-binds variables.
#[cfg(feature = "sparql")]
fn select_for_focus<RDF: QueryRDF>(
    store: &RDF,
    select: &str,
    prefixes: Option<&PrefixMap>,
    focus_node: &RDF::Term,
) -> Result<QuerySolutions<RDF>, ValidationError> {
    let solutions = if focus_node.is_blank_node() {
        store
            .query_select_prebound(&with_prefixes(select, prefixes), &[("this", focus_node)])
            .ok_or_else(|| {
                ValidationError::QueryError(format!(
                    "cannot pre-bind $this to the blank node {focus_node}: the data store cannot pre-bind variables"
                ))
            })?
    } else {
        let values_clause = format!("VALUES ?this {{ {focus_node} }}");
        store.query_select(&with_prefixes(
            &inject_values_into_where(select, &values_clause),
            prefixes,
        ))
    };
    solutions.map_err(ValidationError::select_query_error::<RDF>)
}

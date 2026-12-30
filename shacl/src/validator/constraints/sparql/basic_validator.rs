use crate::error::ValidationError;
use crate::ir::components::BasicSparql;
#[cfg(feature = "sparql")]
use crate::ir::components::with_prefixes;
use crate::ir::{IRComponent, IRSchema, IRShape};
#[cfg(feature = "sparql")]
use crate::validator::constraints::BasicSparqlValidator;
use crate::validator::constraints::NativeValidator;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::path_to_sparql;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::prebound::select_prebound;
#[cfg(feature = "sparql")]
use crate::validator::constraints::sparql::select::validate_select;
use crate::validator::engine::Engine;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::ValidationOutcome;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;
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
        let select = with_prefixes(&self.select().replace("$PATH", &path_str), self.prefixes());

        validate_select(
            component,
            shape,
            self.severity().unwrap_or(shape.severity()),
            value_nodes,
            maybe_path,
            |focus_node| select_prebound(store, &select, &[("this", focus_node)]),
            |resolve| self.message().map(|m| m.interpolate(resolve)).unwrap_or_default(),
        )
    }
}

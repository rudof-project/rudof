use crate::{
    Result, Rudof,
    errors::DataError,
    formats::{IriNormalizationMode, NodeInspectionMode},
    types::{Data, NodeNeighborhood},
    utils::{
        convert_predicate_strings_to_iris, is_selector_shape, parse_node_selector, parse_term, resolution_prefixmap,
        session_base_iri, warn_about_named_graphs,
    },
};
use prefixmap::DerefIri;
use rudof_rdf::rdf_core::Rdf;
use sparql_service::RdfData;

/// Returns a lazy iterator over the neighborhood of every node matched by `node`
pub fn node_neighborhood<'a>(
    rudof: &'a Rudof,
    node: &str,
    predicates: Option<&[String]>,
    mode: Option<&NodeInspectionMode>,
    depth: Option<usize>,
    iri_mode: IriNormalizationMode,
) -> Result<NodeNeighborhood<'a>> {
    let Some(Data::RDFData(rdf)) = rudof.data.as_ref() else {
        return Err(Box::new(DataError::NoRdfDataLoaded).into());
    };
    let rdf: &'a RdfData = rdf;
    warn_about_named_graphs(rdf, "the node inspection");

    let base = session_base_iri(rudof)?;

    // A selector picks the roots out of the data; anything else names one of them, and is
    // read with the term parser so that every term RDF 1.2 defines can be inspected.
    let roots = if is_selector_shape(node) {
        let node_selector = parse_node_selector(node, iri_mode)?
            .deref_iri(base.as_ref(), Some(&rdf.prefixmap().unwrap_or_default()))
            .map_err(|e| {
                Box::new(DataError::FailedTermResolution {
                    term: node.trim().to_owned(),
                    error: e.to_string(),
                })
            })?;
        node_selector
            .nodes(rdf)
            .map_err(|e| Box::new(DataError::FailedArcRetrieval { error: e.to_string() }))?
    } else {
        vec![parse_term(
            node,
            base.as_ref(),
            &resolution_prefixmap(rudof, rdf),
            iri_mode,
        )?]
    };

    let predicates = convert_predicate_strings_to_iris(predicates.unwrap_or_default(), base.as_ref(), rdf)?;
    let directions = mode.copied().unwrap_or_default().directions();

    Ok(NodeNeighborhood::new(
        rdf,
        roots,
        predicates,
        directions,
        depth.unwrap_or(1),
    ))
}

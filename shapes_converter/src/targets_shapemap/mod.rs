//! Converters between SHACL targets and ShEx shape maps
//!
//! | SHACL target | Node selector |
//! | --- | --- |
//! | `sh:targetNode :n` | `:n` |
//! | `sh:targetClass :C`, or a shape that is a class | A SPARQL query with `rdf:type/rdfs:subClassOf*` |
//! | `sh:targetSubjectsOf :p` | `{ FOCUS :p _ }` |
//! | `sh:targetObjectsOf :p` | `{ _ :p FOCUS }` |
//!
//! `{ FOCUS a :C }` becomes `sh:targetClass :C`. This is the only conversion that can change the
//! selected nodes: `sh:targetClass` also selects the instances of the subclasses of `:C`.

pub mod shapemap2targets;
pub mod targets2shapemap;
pub mod targets_shapemap_error;

pub use shapemap2targets::*;
pub use targets_shapemap_error::*;
pub use targets2shapemap::*;

use rudof_iri::IriS;

const QUERY_START: &str = "SELECT DISTINCT ?focus WHERE { ?focus \
     <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <";
const QUERY_END: &str = "> }";

/// The query that selects the SHACL instances of a class: its instances and the ones of its
/// subclasses.
fn instances_query(class: &IriS) -> String {
    format!("{QUERY_START}{}{QUERY_END}", class.as_str())
}

/// The class of a query written by [`instances_query`].
fn class_of_instances_query(query: &str) -> Option<IriS> {
    let class = query.strip_prefix(QUERY_START)?.strip_suffix(QUERY_END)?;
    class.parse().ok()
}

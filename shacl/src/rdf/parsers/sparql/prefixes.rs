//! The prefixes of the SPARQL queries of a shapes graph.
//!
//! <https://www.w3.org/TR/shacl12-sparql/#sparql-prefixes>

use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::RDFNodeParse;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    ApplyRdfParser, SingleStringPropertyParser, ValuesPropertyParser,
};
use rudof_rdf::rdf_core::vocabs::{OwlVocab, ShaclVocab};
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::collections::HashSet;

/// The prefixes of the query of the focus node.
pub(crate) fn prefixes<RDF: FocusRDF>() -> impl RDFNodeParse<RDF, Output = Option<PrefixMap>> {
    ApplyRdfParser::new(|rdf: &mut RDF| {
        let focus = rdf.get_focus_as_term()?.clone();
        let prefixes = prefixes_of(rdf, &focus)?;
        Ok((!prefixes.is_empty()).then_some(prefixes))
    })
}

/// The prefixes of the query of `node`. The focus of `rdf` is `node` at the end.
pub(crate) fn prefixes_of<RDF: FocusRDF>(rdf: &mut RDF, node: &RDF::Term) -> Result<PrefixMap, RDFError> {
    let sources = prefix_sources(rdf, node)?;
    let prefixes = collect_prefixes(rdf, sources);
    rdf.set_focus(node);
    Ok(prefixes)
}

/// The graphs that declare the prefixes of the query of `node`: the values of `sh:prefixes`, or,
/// without one, the graphs that are an instance of a class of graphs.
pub(crate) fn prefix_sources<RDF: FocusRDF>(rdf: &RDF, node: &RDF::Term) -> Result<Vec<RDF::Term>, RDFError> {
    let sources = rdf.objects_for(node, &ShaclVocab::sh_prefixes().into())?;
    let mut sources: Vec<RDF::Term> = sources.into_iter().collect();
    if sources.is_empty() {
        for class in [
            OwlVocab::owl_ontology(),
            IriS::new_unchecked("http://www.w3.org/ns/shacl#ShapesGraph"),
            IriS::new_unchecked("http://www.w3.org/ns/shacl#RulesGraph"),
            IriS::new_unchecked("http://www.w3.org/ns/shacl#DataGraph"),
        ] {
            let class = RDF::iris_as_term(&class);
            let instances = rdf
                .shacl_instances_of(&class)
                .map_err(|e| RDFError::DefaultError { msg: e.to_string() })?;
            sources.extend(instances.into_iter().map(Into::into));
        }
    }
    sources.sort_by_key(ToString::to_string);
    Ok(sources)
}

/// The declarations of `sources`, and of the graphs that they import. A graph can have the name in
/// its `owl:versionIRI`.
pub(crate) fn collect_prefixes<RDF: FocusRDF>(rdf: &mut RDF, sources: Vec<RDF::Term>) -> PrefixMap {
    let version: RDF::IRI = IriS::new_unchecked("http://www.w3.org/2002/07/owl#versionIRI").into();
    let mut prefixes = PrefixMap::new();
    let mut visited = HashSet::new();
    // A loop, as a long chain of imports would overflow the stack
    let mut pending = sources;
    while let Some(node) = pending.pop() {
        if !visited.insert(node.to_string()) {
            continue;
        }
        rdf.set_focus(&node);

        if let Ok(declarations) = ValuesPropertyParser::new(ShaclVocab::sh_declare()).parse_focused(rdf) {
            for declaration in declarations {
                rdf.set_focus(&declaration);
                let prefix = SingleStringPropertyParser::new(ShaclVocab::sh_prefix()).parse_focused(rdf);
                let namespace = SingleStringPropertyParser::new(ShaclVocab::sh_namespace()).parse_focused(rdf);
                if let (Ok(prefix), Ok(namespace)) = (prefix, namespace)
                    && let Ok(iri) = IriS::new(&namespace)
                {
                    prefixes.add_prefix(&prefix, iri);
                }
            }
            rdf.set_focus(&node);
        }

        if let Ok(imports) = ValuesPropertyParser::new(OwlVocab::owl_imports()).parse_focused(rdf) {
            pending.extend(imports);
        }
        if let Ok(graphs) = rdf.subjects_for(&version, &node) {
            pending.extend(graphs);
        }
    }
    prefixes
}

use super::RdfDataError;
use colored::*;
use oxrdf::{
    BlankNode as OxBlankNode, Literal as OxLiteral, NamedNode as OxNamedNode, NamedOrBlankNode as OxSubject,
    Term as OxTerm, Triple as OxTriple,
};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
#[cfg(feature = "qlever")]
use rudof_rdf::rdf_impl::QleverGraphContainer;
#[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
use rudof_rdf::{rdf_core::RdfDataConfig, rdf_impl::OxigraphEndpoint};
use rudof_rdf::{
    rdf_core::{
        BlankNodeMode, BuildRDF, FocusRDF, Matcher, NeighsRDF, RDFFormat, Rdf,
        query::{QueryRDF, QueryResultFormat, QuerySolution, QuerySolutions},
    },
    rdf_impl::{OxigraphInMemory, RdfBackend, ReaderMode},
};
use serde::Serialize;
use serde::ser::SerializeStruct;
use std::collections::HashMap;
use std::io;
use std::str::FromStr;
use std::{collections::HashSet, fmt::Debug, io::Write};

/// Federation aggregator that pairs a single primary [`RdfBackend`] with an
/// optional set of secondary SPARQL endpoints.
///
/// Triple and SPARQL queries are answered by the primary backend and unioned
/// with the results of every endpoint registered in `use_endpoints`. The
/// `endpoints` map is the full catalog (typically populated from
/// [`RdfDataConfig`]); `use_endpoints` is the subset actually queried.
///
/// SPARQL endpoints are not available on `wasm`, where `RdfData` only wraps
/// the primary backend.
#[derive(Clone)]
pub struct RdfData {
    /// Single backend that owns the data. Trait dispatch goes through this.
    primary: RdfBackend,

    /// Catalog of registered endpoints (e.g. loaded from the TOML config).
    /// Not queried directly — only those moved into `use_endpoints` are.
    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    endpoints: HashMap<String, OxigraphEndpoint>,

    /// Endpoints actively unioned with the primary on every query.
    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    use_endpoints: HashMap<String, OxigraphEndpoint>,
}

impl RdfData {
    pub fn new() -> RdfData {
        RdfData {
            primary: RdfBackend::default(),
            #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
            endpoints: HashMap::new(),
            #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
            use_endpoints: HashMap::new(),
        }
    }

    /// Borrow the primary backend.
    pub fn backend(&self) -> &RdfBackend {
        &self.primary
    }

    /// Mutable borrow of the primary backend.
    pub fn backend_mut(&mut self) -> &mut RdfBackend {
        &mut self.primary
    }

    /// Replace the primary backend.
    pub fn set_backend(&mut self, backend: RdfBackend) {
        self.primary = backend;
    }

    /// Replace the QLever-backed primary. Provided for ergonomic parity with
    /// `set_backend(RdfBackend::Qlever(g))`.
    #[cfg(feature = "qlever")]
    pub fn set_qlever(&mut self, graph: QleverGraphContainer) {
        self.primary = RdfBackend::Qlever(graph);
    }

    pub fn reset(&mut self) {
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        self.use_endpoints.clear();
        self.primary = RdfBackend::default();
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn with_rdf_data_config(mut self, rdf_data_config: &RdfDataConfig) -> Result<Self, RdfDataError> {
        let endpoints = rdf_data_config.endpoints();
        for (name, endpoint_description) in endpoints.iter() {
            let sparql_endpoint =
                OxigraphEndpoint::new(endpoint_description.query_url(), endpoint_description.prefixmap()).map_err(
                    |e| RdfDataError::SRDFSparqlFromEndpointDescriptionError {
                        name: name.clone(),
                        url: endpoint_description.query_url().to_string(),
                        err: Box::new(e),
                    },
                )?;
            let sparql_endpoint = sparql_endpoint
                .with_limits(&rdf_data_config.endpoint_limits_for(endpoint_description))
                .with_update_iri(endpoint_description.update_url().cloned());
            self.add_endpoint(name, sparql_endpoint);
        }
        Ok(self)
    }

    /// Eagerly populate the embedded SPARQL store on the in-memory primary so
    /// subsequent `query_select` / `query_ask` calls return real results.
    /// No-op for SPARQL endpoint and QLever primaries (they answer queries
    /// over their own remote / on-disk store already).
    pub fn check_store(&mut self) -> Result<(), RdfDataError> {
        if let Some(g) = self.primary.as_in_memory_mut() {
            g.ensure_store().map_err(|e| RdfDataError::Backend {
                err: Box::new(rudof_rdf::rdf_impl::RdfBackendError::from(e)),
            })?;
        }
        Ok(())
    }

    /// The graph in memory if it has all the data, without endpoints.
    pub fn local_graph_mut(&mut self) -> Option<&mut OxigraphInMemory> {
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        if self.endpoints_to_use().next().is_some() {
            return None;
        }
        self.primary.as_in_memory_mut()
    }

    /// Creates an RdfData from an in-memory RDF graph.
    pub fn from_graph(graph: OxigraphInMemory) -> Result<RdfData, RdfDataError> {
        Ok(RdfData {
            primary: RdfBackend::InMemory(graph),
            #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
            endpoints: HashMap::new(),
            #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
            use_endpoints: HashMap::new(),
        })
    }

    /// Cleans the values of endpoints and graph.
    pub fn clean_all(&mut self) {
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        {
            self.endpoints.clear();
            self.use_endpoints.clear();
        }
        self.primary = RdfBackend::default();
    }

    /// Returns the PrefixMap of the primary backend (empty if the primary
    /// has no prefixes).
    pub fn graph_prefixmap(&self) -> PrefixMap {
        <RdfBackend as Rdf>::prefixmap(&self.primary).unwrap_or_default()
    }

    /// Resets the primary backend to an empty in-memory graph.
    pub fn clean_graph(&mut self) {
        self.primary = RdfBackend::default();
    }

    pub fn from_str(
        data: &str,
        format: &RDFFormat,
        base: Option<&str>,
        reader_mode: &ReaderMode,
    ) -> Result<RdfData, RdfDataError> {
        let mut rdf_data = Self::new();
        rdf_data.merge_from_reader(&mut data.as_bytes(), "String", format, base, reader_mode)?;
        Ok(rdf_data)
    }

    /// Merge the in-memory primary with the graph read from a reader.
    /// Errors if the primary is not an in-memory backend.
    pub fn merge_from_reader<R: io::Read>(
        &mut self,
        read: &mut R,
        source_name: &str,
        format: &RDFFormat,
        base: Option<&str>,
        reader_mode: &ReaderMode,
    ) -> Result<(), RdfDataError> {
        self.merge_document(None, |graph| {
            graph.merge_from_reader(read, source_name, format, base, reader_mode)
        })?
        .map_err(|e| RdfDataError::Backend {
            err: Box::new(rudof_rdf::rdf_impl::RdfBackendError::from(e)),
        })
    }

    /// Merges the triples that `read` adds as one RDF document, see [`OxigraphInMemory::merge_document`].
    /// Errors if the primary is not an in-memory backend.
    pub fn merge_document<T>(
        &mut self,
        source: Option<&str>,
        read: impl FnOnce(&mut OxigraphInMemory) -> T,
    ) -> Result<T, RdfDataError> {
        let backend_name = match &self.primary {
            RdfBackend::InMemory(_) => "in-memory",
            #[cfg(any(all(not(target_family = "wasm"), feature = "sparql"), feature = "jspi"))]
            RdfBackend::Endpoint(_) => "sparql-endpoint",
            #[cfg(all(not(target_family = "wasm"), feature = "qlever"))]
            RdfBackend::Qlever(_) => "qlever",
        };
        let Some(graph) = self.primary.as_in_memory_mut() else {
            return Err(RdfDataError::NotInMemoryBackend { backend: backend_name });
        };
        Ok(graph.merge_document(source, read))
    }

    /// Creates an RdfData from a single endpoint (registered as both catalog
    /// and active federation member; primary is left as an empty in-memory
    /// backend).
    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn from_endpoint(name: &str, endpoint: OxigraphEndpoint) -> RdfData {
        RdfData {
            primary: RdfBackend::default(),
            endpoints: HashMap::from([(name.to_owned(), endpoint.clone())]),
            use_endpoints: HashMap::from([(name.to_owned(), endpoint)]),
        }
    }

    /// Adds an endpoint to the catalog. Not used at query time until
    /// `use_endpoint` selects it.
    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn add_endpoint(&mut self, name: &str, endpoint: OxigraphEndpoint) {
        self.endpoints
            .entry(name.to_owned())
            .and_modify(|e| *e = endpoint.clone())
            .or_insert(endpoint);
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn use_endpoints(&self) -> &HashMap<String, OxigraphEndpoint> {
        &self.use_endpoints
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn endpoints(&self) -> &HashMap<String, OxigraphEndpoint> {
        &self.endpoints
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn use_endpoint(&mut self, name: &str, endpoint: OxigraphEndpoint) {
        self.use_endpoints.insert(name.to_owned(), endpoint);
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn dont_use_endpoint(&mut self, name: &str) {
        self.use_endpoints.remove(name);
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn endpoints_to_use(&self) -> impl Iterator<Item = (&str, &OxigraphEndpoint)> {
        self.use_endpoints
            .iter()
            .map(|(name, endpoint)| (name.as_str(), endpoint))
    }

    pub fn show_blanknode(&self, bn: &OxBlankNode) -> String {
        let str: String = format!("{bn}");
        format!("{}", str.green())
    }

    pub fn show_literal(&self, lit: &OxLiteral) -> String {
        let str = match lit.clone().destruct() {
            (value, None, None, None) => format!("\"{value}\""),
            (value, Some(dt), None, None) => format!("\"{}\"^^{}", value, self.qualify_iri(&dt)),
            (value, _, Some(lang), None) => format!("\"{value}\"@{lang}"),
            (value, _, Some(lang), Some(direction)) => {
                format!("\"{value}\"@{lang}{direction}")
            },
            _ => panic!("Unexpected literal structure <{lit}>"),
        };
        format!("{}", str.red())
    }

    pub fn serialize<W: Write>(&self, format: &RDFFormat, writer: &mut W) -> Result<(), RdfDataError> {
        BuildRDF::serialize(&self.primary, format, writer).map_err(|e| RdfDataError::Serializing {
            format: *format,
            error: format!("{e}"),
        })?;
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for (name, e) in self.use_endpoints.iter() {
            writeln!(writer, "Endpoint {}: {}", name, e.iri())?
        }
        Ok(())
    }

    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    pub fn find_endpoint(&self, name: &str) -> Option<OxigraphEndpoint> {
        self.endpoints.get(name).cloned()
    }

    /// Gets all the triples from the primary backend and the active endpoints.
    /// Can be very expensive on remote backends.
    pub fn all_triples(&self) -> Result<Box<dyn Iterator<Item = OxTriple> + '_>, RdfDataError> {
        let primary_triples: Vec<OxTriple> = self
            .primary
            .triples()
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?
            .collect();
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        {
            let endpoint_triples = self
                .use_endpoints
                .values()
                .flat_map(|e| NeighsRDF::triples(e))
                .flatten();
            Ok(Box::new(primary_triples.into_iter().chain(endpoint_triples)))
        }
        #[cfg(all(target_family = "wasm", not(feature = "jspi")))]
        Ok(Box::new(primary_triples.into_iter()))
    }
}

impl Serialize for RdfData {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("RdfData", 2)?;
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        state.serialize_field("endpoints", &self.endpoints)?;
        // Only the in-memory backend has a meaningful serde representation
        // today; remote backends serialize as nothing.
        if let Some(g) = self.primary.as_in_memory() {
            state.serialize_field("graph", g)?;
        }
        state.end()
    }
}

impl Debug for RdfData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_struct("RdfData");
        debug.field("primary", &self.primary);
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        debug.field("endpoints", &self.endpoints);
        debug.finish()
    }
}

impl Default for RdfData {
    fn default() -> Self {
        Self::new()
    }
}

impl Rdf for RdfData {
    type IRI = OxNamedNode;
    type BNode = OxBlankNode;
    type Literal = OxLiteral;
    type Subject = OxSubject;
    type Term = OxTerm;
    type Triple = OxTriple;
    type Err = RdfDataError;

    fn prefixmap(&self) -> Option<PrefixMap> {
        let primary_pm = <RdfBackend as Rdf>::prefixmap(&self.primary);
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        if !self.use_endpoints.is_empty() {
            let mut pm = primary_pm.unwrap_or_default();
            for e in self.use_endpoints.values() {
                pm.merge(e.prefixmap().clone());
            }
            return Some(pm);
        }
        primary_pm
    }

    fn qualify_iri(&self, node: &Self::IRI) -> String {
        let iri = IriS::from_str(node.as_str()).unwrap_or_else(|_| IriS::new_unchecked(node.as_str()));
        // Try the primary's prefixmap, then each active endpoint's.
        if let Some(pm) = <RdfBackend as Rdf>::prefixmap(&self.primary)
            && let Some(q) = pm.qualify_optional(&iri)
        {
            return q;
        }
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for endpoint in self.use_endpoints.values() {
            if let Some(q) = endpoint.prefixmap().qualify_optional(&iri) {
                return q;
            }
        }
        format!("{node}")
    }

    fn qualify_subject(&self, subj: &Self::Subject) -> String {
        match subj {
            OxSubject::BlankNode(bn) => self.show_blanknode(bn),
            OxSubject::NamedNode(n) => self.qualify_iri(n),
        }
    }

    fn qualify_term(&self, term: &Self::Term) -> String {
        match term {
            OxTerm::BlankNode(bn) => self.show_blanknode(bn),
            OxTerm::Literal(lit) => self.show_literal(lit),
            OxTerm::NamedNode(n) => self.qualify_iri(n),
            OxTerm::Triple(_) => unimplemented!(),
        }
    }

    fn resolve_prefix_local(&self, prefix: &str, local: &str) -> Result<IriS, prefixmap::error::PrefixMapError> {
        if let Some(pm) = <RdfBackend as Rdf>::prefixmap(&self.primary)
            && let Ok(iri) = pm.resolve_prefix_local(prefix, local)
        {
            return Ok(iri);
        }
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for endpoint in self.use_endpoints.values() {
            if let Ok(iri) = endpoint.prefixmap().resolve_prefix_local(prefix, local) {
                return Ok(iri);
            }
        }
        Err(prefixmap::error::PrefixMapError::PrefixNotFound {
            prefix: prefix.to_owned(),
            prefixmap: Box::new(PrefixMap::new()),
        })
    }
}

impl QueryRDF for RdfData {
    fn query_construct(&self, query_str: &str, format: &QueryResultFormat) -> Result<String, RdfDataError>
    where
        Self: Sized,
    {
        #[cfg_attr(all(target_family = "wasm", not(feature = "jspi")), allow(unused_mut))]
        let mut out = self
            .primary
            .query_construct(query_str, format)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?;
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for (_name, endpoint) in self.endpoints_to_use() {
            let extra = endpoint.query_construct(query_str, format)?;
            out.push_str(&extra);
        }
        Ok(out)
    }

    fn query_select(&self, query_str: &str) -> Result<QuerySolutions<RdfData>, RdfDataError>
    where
        Self: Sized,
    {
        let mut sols: QuerySolutions<RdfData> = QuerySolutions::empty();

        // Primary backend.
        let primary_sols = self
            .primary
            .query_select(query_str)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?;
        let primary_pm = <RdfBackend as Rdf>::prefixmap(&self.primary).unwrap_or_default();
        let converted: Vec<QuerySolution<RdfData>> = primary_sols.iter().map(|s| s.convert(Clone::clone)).collect();
        sols.extend(converted, primary_pm);

        // Federated endpoints.
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for (_, endpoint) in self.endpoints_to_use() {
            let new_sols = endpoint.query_select(query_str)?;
            let new_sols_converted: Vec<QuerySolution<RdfData>> =
                new_sols.iter().map(|s| s.convert(Clone::clone)).collect();
            sols.extend(new_sols_converted, endpoint.prefixmap().clone());
        }
        Ok(sols)
    }

    fn query_ask(&self, query: &str) -> Result<bool, Self::Err> {
        if self
            .primary
            .query_ask(query)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?
        {
            return Ok(true);
        }
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for (_, endpoint) in self.endpoints_to_use() {
            if endpoint.query_ask(query)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Pre-binds only when there are no federated endpoints, which cannot pre-bind.
    fn query_select_prebound(
        &self,
        query_str: &str,
        bindings: &[(&str, &Self::Term)],
    ) -> Option<Result<QuerySolutions<RdfData>, RdfDataError>> {
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        if self.endpoints_to_use().next().is_some() {
            return None;
        }
        let solutions = match self.primary.query_select_prebound(query_str, bindings)? {
            Ok(solutions) => solutions,
            Err(e) => return Some(Err(RdfDataError::Backend { err: Box::new(e) })),
        };
        let pm = <RdfBackend as Rdf>::prefixmap(&self.primary).unwrap_or_default();
        let mut sols = QuerySolutions::empty();
        sols.extend(solutions.iter().map(|s| s.convert(Clone::clone)).collect(), pm);
        Some(Ok(sols))
    }

    fn query_ask_prebound(
        &self,
        query_str: &str,
        bindings: &[(&str, &Self::Term)],
    ) -> Option<Result<bool, RdfDataError>> {
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        if self.endpoints_to_use().next().is_some() {
            return None;
        }
        let answer = self.primary.query_ask_prebound(query_str, bindings)?;
        Some(answer.map_err(|e| RdfDataError::Backend { err: Box::new(e) }))
    }
}

impl NeighsRDF for RdfData {
    fn triples(&self) -> Result<impl Iterator<Item = Self::Triple>, Self::Err> {
        // Materialize the primary so the iterator is `'static`; otherwise we
        // can't chain with the endpoint iterators (which are also lazy).
        #[cfg_attr(all(target_family = "wasm", not(feature = "jspi")), allow(unused_mut))]
        let mut triples: Vec<OxTriple> = self
            .primary
            .triples()
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?
            .collect();
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        triples.extend(self.use_endpoints.values().flat_map(|e| {
            NeighsRDF::triples(e)
                .map(Iterator::collect::<Vec<_>>)
                .unwrap_or_default()
        }));
        let iter: Box<dyn Iterator<Item = OxTriple> + '_> = Box::new(triples.into_iter());
        Ok(iter)
    }

    fn triples_matching<S, P, O>(
        &self,
        subject: &S,
        predicate: &P,
        object: &O,
    ) -> Result<impl Iterator<Item = Self::Triple> + '_, Self::Err>
    where
        S: Matcher<Self::Subject>,
        P: Matcher<Self::IRI>,
        O: Matcher<Self::Term>,
    {
        #[cfg_attr(all(target_family = "wasm", not(feature = "jspi")), allow(unused_mut))]
        let mut triples: Vec<OxTriple> = self
            .primary
            .triples_matching(subject, predicate, object)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?
            .collect();
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for e in self.use_endpoints.values() {
            triples.extend(e.triples_matching(subject, predicate, object)?);
        }
        Ok(triples.into_iter())
    }

    fn prefetch_outgoing_arcs(&self, subjects: &[Self::Subject], preds: &[Self::IRI]) -> Result<(), Self::Err> {
        self.primary
            .prefetch_outgoing_arcs(subjects, preds)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?;
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for endpoint in self.use_endpoints.values() {
            endpoint.prefetch_outgoing_arcs(subjects, preds)?;
        }
        Ok(())
    }

    fn outgoing_arcs_from_list(
        &self,
        subject: &Self::Subject,
        preds: &[Self::IRI],
    ) -> Result<(HashMap<Self::IRI, HashSet<Self::Term>>, Vec<Self::IRI>), Self::Err> {
        // Primary backend (in-memory or endpoint-backed): uses its own FILTER query when available
        #[cfg_attr(all(target_family = "wasm", not(feature = "jspi")), allow(unused_mut))]
        let (mut results, reminder) = self
            .primary
            .outgoing_arcs_from_list(subject, preds)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })?;
        // Active SPARQL endpoints: each issues a single FILTER query for only the needed predicates
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for endpoint in self.use_endpoints.values() {
            let (ep_results, _) = endpoint.outgoing_arcs_from_list(subject, preds)?;
            for (pred, objects) in ep_results {
                results.entry(pred).or_default().extend(objects);
            }
        }
        // The remainder comes from the primary backend only: remainder predicates are not
        // fetched from SPARQL endpoints (expensive), so closed-shape validation sees local
        // data but not live endpoints.
        Ok((results, reminder))
    }
}

impl FocusRDF for RdfData {
    fn set_focus(&mut self, focus: &Self::Term) {
        self.primary.set_focus(focus);
    }

    fn get_focus(&self) -> Option<&Self::Term> {
        self.primary.get_focus()
    }
}

impl BuildRDF for RdfData {
    fn empty() -> Self {
        RdfData::new()
    }

    fn add_base(&mut self, base: &Option<IriS>) {
        self.primary.add_base(base);
    }

    fn add_prefix(&mut self, alias: &str, iri: &IriS) {
        self.primary.add_prefix(alias, iri);
    }

    fn set_prefix_map(&mut self, prefix_map: PrefixMap) {
        self.primary.set_prefix_map(prefix_map);
    }

    fn merge_prefixes(&mut self, prefix_map: PrefixMap) {
        self.primary.merge_prefixes(prefix_map);
    }

    fn add_triple<S, P, O>(&mut self, subj: S, pred: P, obj: O) -> Result<(), Self::Err>
    where
        S: Into<Self::Subject>,
        P: Into<Self::IRI>,
        O: Into<Self::Term>,
    {
        self.primary
            .add_triple(subj, pred, obj)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })
    }

    fn add_triple_in_graph<G, S, P, O>(&mut self, graph: G, subj: S, pred: P, obj: O) -> Result<(), Self::Err>
    where
        G: Into<Self::Subject>,
        S: Into<Self::Subject>,
        P: Into<Self::IRI>,
        O: Into<Self::Term>,
    {
        self.primary
            .add_triple_in_graph(graph, subj, pred, obj)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })
    }

    fn remove_triple<S, P, O>(&mut self, subj: S, pred: P, obj: O) -> Result<(), Self::Err>
    where
        S: Into<Self::Subject>,
        P: Into<Self::IRI>,
        O: Into<Self::Term>,
    {
        self.primary
            .remove_triple(subj, pred, obj)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })
    }

    fn add_type<S, T>(&mut self, node: S, type_: T) -> Result<(), Self::Err>
    where
        S: Into<Self::Subject>,
        T: Into<Self::Term>,
    {
        self.primary
            .add_type(node, type_)
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })
    }

    fn serialize<W: Write>(&self, format: &RDFFormat, writer: &mut W) -> Result<(), Self::Err> {
        self.serialize_with_blank_node_mode(format, BlankNodeMode::default(), writer)
    }

    fn serialize_with_blank_node_mode<W: Write>(
        &self,
        format: &RDFFormat,
        mode: BlankNodeMode,
        writer: &mut W,
    ) -> Result<(), Self::Err> {
        BuildRDF::serialize_with_blank_node_mode(&self.primary, format, mode, writer).map_err(|e| {
            RdfDataError::Serializing {
                format: *format,
                error: format!("{e}"),
            }
        })?;
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        for (name, endpoint) in &self.endpoints {
            writeln!(writer, "Endpoint {}: {}", name, endpoint.iri())?;
        }
        Ok(())
    }

    fn add_bnode(&mut self) -> Result<Self::BNode, Self::Err> {
        self.primary
            .add_bnode()
            .map_err(|e| RdfDataError::Backend { err: Box::new(e) })
    }
}

#[cfg(test)]
mod tests {
    use rudof_iri::iri;

    use super::*;

    #[test]
    fn test_rdf_data_from_str() {
        let data = "<http://example.org/subject> <http://example.org/predicate> <http://example.org/object> .";
        let rdf_data = RdfData::from_str(data, &RDFFormat::NTriples, None, &ReaderMode::Lax);
        assert!(rdf_data.is_ok());
        let rdf_data = rdf_data.unwrap();
        assert_eq!(rdf_data.backend().as_in_memory().unwrap().triples().unwrap().count(), 1);
    }

    #[test]
    fn test_build_rdf_data() {
        let mut rdf_data = RdfData::new();
        rdf_data.add_prefix("ex", &IriS::from_str("http://example.org/").unwrap());
        rdf_data
            .add_triple(
                iri!("http://example.org/alice"),
                iri!("http://example.org/knows"),
                iri!("http://example.org/bob"),
            )
            .unwrap();
        assert_eq!(rdf_data.backend().as_in_memory().unwrap().triples().unwrap().count(), 1);
    }

    #[test]
    fn the_remainder_has_all_the_predicates_if_none_is_requested() {
        let data = "<http://example.org/a> <http://example.org/p> <http://example.org/b> .";
        let rdf_data = RdfData::from_str(data, &RDFFormat::NTriples, None, &ReaderMode::Strict).unwrap();
        let (arcs, remainder) = rdf_data
            .outgoing_arcs_from_list(&OxNamedNode::new_unchecked("http://example.org/a").into(), &[])
            .unwrap();
        assert!(arcs.is_empty());
        assert_eq!(remainder, [OxNamedNode::new_unchecked("http://example.org/p")]);
    }

    #[test]
    #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
    fn the_configured_update_url_reaches_the_endpoint() {
        use rudof_rdf::rdf_core::EndpointDescription;

        let description = EndpointDescription::new_unchecked("local", "http://localhost:7878/query")
            .with_update_query(Some(iri!("http://localhost:7878/update")));
        let config = RdfDataConfig::new().with_endpoints(HashMap::from([("local".to_owned(), description)]));

        let rdf_data = RdfData::new().with_rdf_data_config(&config).unwrap();

        assert_eq!(
            rdf_data.endpoints()["local"].update_iri().as_str(),
            "http://localhost:7878/update"
        );
    }
}

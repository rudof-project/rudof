use crate::{
    Result, Rudof,
    api::data::implementations::{
        add_triple, add_triples, begin_staging, commit_staging, compare_data, dereference, diff_data, list_endpoints,
        load_data, load_service_description, node_neighborhood, remove_triple, remove_triples, reset_data,
        reset_service_description, rollback_staging, serialize_data, serialize_service_description, show_node_info,
        staging, staging_depth, triples,
    },
    formats::{
        DataFormat, DataReaderMode, InputSpec, IriNormalizationMode, NodeInspectionMode, ResultDataFormat,
        ResultServiceFormat,
    },
    types::{DataDiff, GraphRelation, NodeNeighborhood, StagingGuard, SubgraphMode, Triples},
};
use rudof_rdf::rdf_core::visualizer::PredicateNodes;
use rudof_rdf::rdf_impl::EndpointStrategy;
use rudof_viz::VizEngine;
use std::io;

/// Operations for managing RDF data.
pub trait DataOperations {
    /// Loads RDF data from one or more input sources.
    ///
    /// # Arguments
    ///
    /// * `data` - Optional array of input specifications defining data sources (uses None by default)
    /// * `data_format` - The RDF format of the input data (uses default if None)
    /// * `base` - Optional base IRI for resolving relative IRIs (uses default if None)
    /// * `endpoint` - Optional SPARQL endpoint URL to load data from. If stablished it overrides data (uses None by default)
    /// * `reader_mode` - The parsing mode (uses default if None)
    /// * `endpoint_strategy` - How `endpoint` (if given) answers lookups: SPARQL queries
    ///   or HTTP dereferencing. Ignored when `endpoint` is `None`.
    ///
    /// # Errors
    ///
    /// Returns an error if the data cannot be parsed or loaded.
    fn load_data(
        &mut self,
        data: Option<&[InputSpec]>,
        data_format: Option<&DataFormat>,
        base: Option<&str>,
        endpoint: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        merge: Option<bool>,
        prefixes: Option<&[InputSpec]>,
        endpoint_strategy: EndpointStrategy,
    ) -> Result<()>;

    /// Serializes the current RDF data to a writer.
    ///
    /// # Arguments
    ///
    /// * `result_data_format` - Optional output format (uses default if None)
    /// * `viz_engine` - Optional visualization engine to use for image formats (SVG/PNG); uses
    ///   `VizEngine::PlantUml` if None. Ignored for non-image formats.
    /// * `predicate_nodes` - Optional choice of the predicates that are nodes in the diagrams of RDF
    ///   graphs; uses the configuration if None
    /// * `writer` - The destination to write the serialized data to
    ///
    /// # Errors
    ///
    /// Returns an error if serialization fails.
    fn serialize_data<W: io::Write>(
        &mut self,
        result_data_format: Option<&ResultDataFormat>,
        viz_engine: Option<&VizEngine>,
        predicate_nodes: Option<PredicateNodes>,
        writer: &mut W,
    ) -> Result<()>;

    /// Resets the current data to an empty state.
    fn reset_data(&mut self);

    /// Loads a SPARQL service description from an input specification.
    ///
    /// # Arguments
    ///
    /// * `service` - Input specification defining the service description source
    /// * `data_format` - Optional format (uses default if None)
    /// * `reader_mode` - Optional parsing mode (uses default if None)
    /// * `base` - Optional base IRI for resolving relative IRIs in the service description (uses default if None)
    ///
    /// # Errors
    ///
    /// Returns an error if the service description cannot be parsed or loaded.
    fn load_service_description(
        &mut self,
        service: &InputSpec,
        data_format: Option<&DataFormat>,
        reader_mode: Option<&DataReaderMode>,
        base: Option<&str>,
    ) -> Result<()>;

    /// Serializes the current service description to a writer.
    ///
    /// # Arguments
    ///
    /// * `result_service_format` - Optional output format for the service description (uses default if None)
    /// * `writer` - The destination to write the serialized service description to
    ///
    /// # Errors
    ///
    /// Returns an error if no service description is loaded or serialization fails.
    fn serialize_service_description<W: io::Write>(
        &self,
        result_service_format: Option<&ResultServiceFormat>,
        writer: &mut W,
    ) -> Result<()>;

    /// Resets the current service description.
    fn reset_service_description(&mut self);

    /// Shows detailed information about a node in the current RDF data.
    ///
    /// # Arguments
    ///
    /// * `node` - Node identifier (IRI or prefixed name) to inspect
    /// * `predicates` - Optional list of predicates used to filter displayed relations
    /// * `show_node_mode` - Optional inspection mode controlling the level of detail (uses default if None)
    /// * `depth` - Optional maximum traversal depth when expanding related nodes (uses 1 by default)
    /// * `show_hyperlinks` - Whether hyperlinks should be included in the output (uses false by default)
    /// * `show_colors` - Whether colored output should be used (uses false by default)
    /// * `iri_mode` - IRI normalization mode to apply when parsing the node identifier
    /// * `writer` - The destination to write the node information to
    ///
    /// # Errors
    ///
    /// Returns an error if the node information cannot be retrieved or serialized.
    fn show_node_info<W: io::Write>(
        &mut self,
        node: &str,
        predicates: Option<&[String]>,
        show_node_mode: Option<&NodeInspectionMode>,
        depth: Option<usize>,
        show_hyperlinks: Option<bool>,
        show_colors: Option<bool>,
        iri_mode: IriNormalizationMode,
        writer: &mut W,
    ) -> Result<()>;

    /// Returns a lazy iterator over the neighborhood of every node matched by `node`
    ///
    /// # Arguments
    ///
    /// * `node` - The node whose neighborhood is traversed: a term, written as in
    ///   [`add_triple`](Self::add_triple), or a node selector (`{FOCUS ex:knows _}`,
    ///   `SPARQL "…"`) selecting the nodes to start from
    /// * `predicates` - Optional list of predicates; when given, only arcs with these predicates are followed
    /// * `mode - Optional inspection mode selecting the arc directions
    /// * `depth`- Optional maximum transversal depth (default is 1)
    /// * `iri_mode` - IRI normalization mode to apply when parsing the node identifier
    ///
    /// # Errors
    ///
    /// Returns an error if no RDF data is loaded or the node selector or predicates can´t be resolved.
    fn node_neighborhood<'a>(
        &'a self,
        node: &str,
        predicates: Option<&[String]>,
        mode: Option<&NodeInspectionMode>,
        depth: Option<usize>,
        iri_mode: IriNormalizationMode,
    ) -> Result<NodeNeighborhood<'a>>;

    /// Adds a triple to the current RDF data.
    ///
    /// # Arguments
    ///
    /// * `subject` - The subject, as an IRI (`<http://example.org/alice>`, `ex:alice`)
    ///   or a blank node (`_:b1`)
    /// * `predicate` - The predicate, as an angle-bracketed IRI or a prefixed name
    /// * `object` - The object, as an IRI, a blank node, a literal (`"Alice"`,
    ///   `"Alice"@en`, `"Shalom"@he--rtl`, `23`, `"23"^^xsd:integer`) or an RDF 1.2
    ///   triple term (`<<( ex:alice ex:name "Alice" )>>`, which may nest another one)
    /// * `iri_mode` - IRI normalization mode to apply when parsing the terms
    ///
    /// Terms are read in RDF 1.2 Turtle syntax, so an IRI written inside a triple term
    /// has to be bracketed or prefixed even in the lax mode, which wraps a bare IRI only
    /// when the whole term is one. Prefixed names are resolved against the prefixes of
    /// the loaded data, supplemented by the session's default prefixes. Adding a triple
    /// the data already contains changes nothing, an RDF graph being a set of triples.
    ///
    /// # Errors
    ///
    /// Returns an error if no RDF data is loaded, or if a term cannot be parsed or
    /// its prefix resolved.
    ///
    /// Also if the data cannot be modified: only the in-memory graph can be. A SPARQL
    /// endpoint and the QLever backend are read-only, and so is data federated with
    /// SPARQL endpoints — the local graph of such a session is deliberately not
    /// written to instead, since [`triples`](Self::triples) reads it and the
    /// endpoints' as one.
    fn add_triple(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        iri_mode: IriNormalizationMode,
    ) -> Result<()>;

    /// Removes a triple from the current RDF data.
    ///
    /// # Arguments
    ///
    /// As [`add_triple`](Self::add_triple).
    ///
    /// # Errors
    ///
    /// As [`add_triple`](Self::add_triple).
    fn remove_triple(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        iri_mode: IriNormalizationMode,
    ) -> Result<()>;

    /// Adds several triples to the current RDF data in one operation.
    ///
    /// # Arguments
    ///
    /// * `triples` - The triples to add, each one written as in
    ///   [`add_triple`](Self::add_triple)
    /// * `iri_mode` - As [`add_triple`](Self::add_triple)
    ///
    /// Every triple is parsed before any of them is added, so a batch holding a triple
    /// that cannot be parsed changes nothing at all.
    ///
    /// # Errors
    ///
    /// As [`add_triple`](Self::add_triple), for the first triple that cannot be parsed.
    fn add_triples(&mut self, triples: &[(&str, &str, &str)], iri_mode: IriNormalizationMode) -> Result<()>;

    /// Removes several triples from the current RDF data in one operation.
    ///
    /// # Arguments
    ///
    /// As [`add_triples`](Self::add_triples).
    ///
    /// # Errors
    ///
    /// As [`add_triples`](Self::add_triples).
    fn remove_triples(&mut self, triples: &[(&str, &str, &str)], iri_mode: IriNormalizationMode) -> Result<()>;

    /// Opens a staging frame over the loaded RDF data, so that the changes made from
    /// now on can be kept with [`commit_staging`](Self::commit_staging) or discarded
    /// with [`rollback_staging`](Self::rollback_staging).
    ///
    /// Returns the new staging depth: frames nest, and the innermost one is the one a
    /// commit or a rollback closes.
    ///
    /// # What is staged, and what is not
    ///
    /// The loaded **data**, and nothing else. Loaded schemas, shapemaps, prefixes and
    /// configuration are session state. What a rollback does clear is the state computed
    /// *from* the data it discards: the SHACL and ShEx validation results,
    /// the query results and the loaded SPARQL query.
    ///
    /// # Cost
    ///
    /// Rolling back costs what was staged, not the size of the graph: each triple
    /// added or removed in the frame is remembered so it can be undone. A command
    /// that cannot be undone triple by triple ([`load_data`](Self::load_data),
    /// `dereference`, [`reset_data`](Self::reset_data)) instead makes the frame
    /// remember the data as a whole.
    ///
    /// Remembering it is cheap to do and not cheap to keep: the graph is shared with
    /// the frame rather than copied, and the next write to it copies it once, so a
    /// load inside a frame leaves the graph resident twice until the frame closes.
    /// One frame pays that once however many such commands it runs, but nested frames
    /// pay it once each. A large graph is therefore better staged as triple deltas
    /// with [`add_triples`](Self::add_triples) /
    /// [`remove_triples`](Self::remove_triples), with the loads left outside the
    /// frame.
    ///
    /// # Errors
    ///
    /// Returns an error if no RDF data is loaded, or if the loaded data cannot be
    /// modified, as [`add_triple`](Self::add_triple) does.
    fn begin_staging(&mut self) -> Result<usize>;

    /// Keeps the changes staged in the innermost open frame, closing it.
    ///
    /// A frame nested in another hands its changes over to the enclosing frame, so
    /// rolling that one back still undoes them. Committing the outermost frame makes
    /// them final.
    ///
    /// # Errors
    ///
    /// Returns [`DataError::NoStagingFrame`](crate::errors::DataError::NoStagingFrame)
    /// if no frame is open.
    fn commit_staging(&mut self) -> Result<()>;

    /// Discards the changes staged in the innermost open frame, closing it and
    /// putting the loaded data back as it was when the frame was opened.
    ///
    /// See [`begin_staging`](Self::begin_staging) for what is put back and what is
    /// cleared.
    ///
    /// # Errors
    ///
    /// Returns [`DataError::NoStagingFrame`](crate::errors::DataError::NoStagingFrame)
    /// if no frame is open, or
    /// [`DataError::FailedStagingRollback`](crate::errors::DataError::FailedStagingRollback)
    /// if the data could not be put back, in which case the frame is closed all the
    /// same and the data may be left part-way.
    fn rollback_staging(&mut self) -> Result<()>;

    /// How many staging frames are open, zero when nothing is staged.
    fn staging_depth(&self) -> usize;

    /// Opens a staging frame as [`begin_staging`](Self::begin_staging) does, and
    /// returns a guard that closes it: dropping the guard rolls the frame back unless
    /// it was committed.
    ///
    /// # Errors
    ///
    /// As [`begin_staging`](Self::begin_staging).
    fn staging(&mut self) -> Result<StagingGuard<'_>>;

    /// Returns an iterator over the triples of the current RDF data matching a
    /// pattern.
    ///
    /// # Arguments
    ///
    /// * `subject` - The subject to match, as in [`add_triple`](Self::add_triple);
    ///   `None` matches any subject
    /// * `predicate` - The predicate to match; `None` matches any predicate
    /// * `object` - The object to match; `None` matches any object
    /// * `iri_mode` - IRI normalization mode to apply when parsing the terms
    ///
    /// All three `None` walks the whole graph. The iterator borrows the data, which
    /// therefore cannot be modified while its triples are being walked.
    ///
    /// Each [`Triple`](crate::types::Triple) it yields holds the terms of the data
    /// itself, so their text is the text this operation,
    /// [`add_triple`](Self::add_triple) and [`remove_triple`](Self::remove_triple)
    /// read: a triple read from the graph goes back into them unedited, in either IRI
    /// mode.
    ///
    /// # Errors
    ///
    /// Returns an error if no RDF data is loaded, or if a term of the pattern cannot
    /// be parsed or its prefix resolved.
    ///
    /// # Note
    ///
    /// The triples are retrieved before the iterator is returned, and a pattern with
    /// a SPARQL endpoint or the QLever backend as the data retrieves them from there:
    /// an unconstrained pattern then pulls the whole remote graph.
    fn triples<'a>(
        &'a self,
        subject: Option<&str>,
        predicate: Option<&str>,
        object: Option<&str>,
        iri_mode: IriNormalizationMode,
    ) -> Result<Triples<'a>>;

    /// Compares two RDF graphs up to blank node renaming.
    ///
    /// The second graph is read from its input; the first one too, or is the
    /// currently loaded data when `data1` is None. The loaded data is never
    /// modified. RDF 1.2 triple terms are supported.
    ///
    /// # Arguments
    ///
    /// * `data1` - Input specification of the first graph (the loaded data if None,
    ///   which must then be an in-memory graph; `format1` and `base1` are ignored)
    /// * `data2` - Input specification of the second graph
    /// * `format1` - Format of the first graph (Turtle if None)
    /// * `format2` - Format of the second graph (Turtle if None)
    /// * `base1` - Optional base IRI for the first graph (uses default if None)
    /// * `base2` - Optional base IRI for the second graph (uses default if None)
    /// * `reader_mode` - Parsing mode for both graphs (uses default if None)
    /// * `mode` - How blank nodes may be mapped when checking containment
    ///   ([`SubgraphMode::Injective`] if None)
    ///
    /// # Returns
    ///
    /// [`GraphRelation::Isomorphic`] if the graphs are isomorphic,
    /// [`GraphRelation::Equivalent`] if each is contained in the other without being isomorphic
    /// (only with the homomorphic and entailment modes),
    /// [`GraphRelation::Subgraph`] if the first is contained in the second but not the other way round,
    /// [`GraphRelation::Supergraph`] if the second is contained in the first but not the other way round,
    /// and [`GraphRelation::Different`] otherwise.
    ///
    /// # Errors
    ///
    /// Returns an error if an input cannot be read or parsed, or its format is not an RDF format.
    fn compare_data(
        &self,
        data1: Option<&InputSpec>,
        data2: &InputSpec,
        format1: Option<&DataFormat>,
        format2: Option<&DataFormat>,
        base1: Option<&str>,
        base2: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        mode: Option<&SubgraphMode>,
    ) -> Result<GraphRelation>;

    /// Like [`compare_data`](Self::compare_data), but also returns the triples of
    /// each graph that the other one does not have, the blank node mapping used,
    /// and the prefixes of both documents to write them.
    ///
    /// When one graph is contained in the other the diff is exact. Otherwise the
    /// best blank node mapping is searched for, in at most `exact_search_limit`
    /// steps (100 000 if None); past it a heuristic mapping is used and the diff
    /// is marked as not exact.
    ///
    /// # Errors
    ///
    /// Returns an error if an input cannot be read or parsed, or its format is not an RDF format.
    fn diff_data(
        &self,
        data1: Option<&InputSpec>,
        data2: &InputSpec,
        format1: Option<&DataFormat>,
        format2: Option<&DataFormat>,
        base1: Option<&str>,
        base2: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        mode: Option<&SubgraphMode>,
        exact_search_limit: Option<usize>,
    ) -> Result<DataDiff>;

    /// Lists the registered SPARQL endpoints.
    ///
    /// Returns:
    ///     List of (name, url) tuples for known endpoints.
    fn list_endpoints(&mut self) -> Result<Vec<(String, String)>>;

    /// Dereferences `uri` over HTTP(S) and merges the resulting RDF data.
    ///
    /// Sends a GET request content-negotiating for an RDF serialization
    /// (`text/turtle`, `application/rdf+xml`, `application/ld+json`, ...),
    /// following redirects, and parses the response body using the format
    /// indicated by its `Content-Type` header (falling back to Turtle if the
    /// header is missing or unrecognized).
    ///
    /// # Arguments
    ///
    /// * `uri` - The absolute IRI to dereference
    /// * `reader_mode` - The parsing mode (uses default if None)
    /// * `merge` - Whether to merge with existing data or replace it (defaults to true)
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails, the response status is not
    /// successful, or the body cannot be parsed as RDF.
    fn dereference(&mut self, uri: &str, reader_mode: Option<&DataReaderMode>, merge: Option<bool>) -> Result<()>;
}

impl DataOperations for Rudof {
    fn load_data(
        &mut self,
        data: Option<&[InputSpec]>,
        data_format: Option<&DataFormat>,
        base: Option<&str>,
        endpoint: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        merge: Option<bool>,
        prefixes: Option<&[InputSpec]>,
        endpoint_strategy: EndpointStrategy,
    ) -> Result<()> {
        load_data(
            self,
            data,
            data_format,
            base,
            endpoint,
            reader_mode,
            merge,
            prefixes,
            endpoint_strategy,
        )
    }

    fn serialize_data<W: io::Write>(
        &mut self,
        result_data_format: Option<&ResultDataFormat>,
        viz_engine: Option<&VizEngine>,
        predicate_nodes: Option<PredicateNodes>,
        writer: &mut W,
    ) -> Result<()> {
        serialize_data(self, result_data_format, viz_engine, predicate_nodes, writer)
    }

    fn reset_data(&mut self) {
        reset_data(self)
    }

    fn load_service_description(
        &mut self,
        service: &InputSpec,
        data_format: Option<&DataFormat>,
        reader_mode: Option<&DataReaderMode>,
        base: Option<&str>,
    ) -> Result<()> {
        load_service_description(self, service, data_format, reader_mode, base)
    }

    fn serialize_service_description<W: io::Write>(
        &self,
        result_service_format: Option<&ResultServiceFormat>,
        writer: &mut W,
    ) -> Result<()> {
        serialize_service_description(self, result_service_format, writer)
    }

    fn reset_service_description(&mut self) {
        reset_service_description(self)
    }

    fn show_node_info<W: io::Write>(
        &mut self,
        node: &str,
        predicates: Option<&[String]>,
        show_node_mode: Option<&NodeInspectionMode>,
        depth: Option<usize>,
        show_hyperlinks: Option<bool>,
        show_colors: Option<bool>,
        iri_mode: IriNormalizationMode,
        writer: &mut W,
    ) -> Result<()> {
        show_node_info(
            self,
            node,
            predicates,
            show_node_mode,
            depth,
            show_hyperlinks,
            show_colors,
            iri_mode,
            writer,
        )
    }

    fn node_neighborhood<'a>(
        &'a self,
        node: &str,
        predicates: Option<&[String]>,
        mode: Option<&NodeInspectionMode>,
        depth: Option<usize>,
        iri_mode: IriNormalizationMode,
    ) -> Result<NodeNeighborhood<'a>> {
        node_neighborhood(self, node, predicates, mode, depth, iri_mode)
    }

    fn add_triple(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        iri_mode: IriNormalizationMode,
    ) -> Result<()> {
        add_triple(self, subject, predicate, object, iri_mode)
    }

    fn remove_triple(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        iri_mode: IriNormalizationMode,
    ) -> Result<()> {
        remove_triple(self, subject, predicate, object, iri_mode)
    }

    fn add_triples(&mut self, triples: &[(&str, &str, &str)], iri_mode: IriNormalizationMode) -> Result<()> {
        add_triples(self, triples, iri_mode)
    }

    fn remove_triples(&mut self, triples: &[(&str, &str, &str)], iri_mode: IriNormalizationMode) -> Result<()> {
        remove_triples(self, triples, iri_mode)
    }

    fn begin_staging(&mut self) -> Result<usize> {
        begin_staging(self)
    }

    fn commit_staging(&mut self) -> Result<()> {
        commit_staging(self)
    }

    fn rollback_staging(&mut self) -> Result<()> {
        rollback_staging(self)
    }

    fn staging_depth(&self) -> usize {
        staging_depth(self)
    }

    fn staging(&mut self) -> Result<StagingGuard<'_>> {
        staging(self)
    }

    fn triples<'a>(
        &'a self,
        subject: Option<&str>,
        predicate: Option<&str>,
        object: Option<&str>,
        iri_mode: IriNormalizationMode,
    ) -> Result<Triples<'a>> {
        triples(self, subject, predicate, object, iri_mode)
    }

    fn list_endpoints(&mut self) -> Result<Vec<(String, String)>> {
        list_endpoints(self)
    }

    fn compare_data(
        &self,
        data1: Option<&InputSpec>,
        data2: &InputSpec,
        format1: Option<&DataFormat>,
        format2: Option<&DataFormat>,
        base1: Option<&str>,
        base2: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        mode: Option<&SubgraphMode>,
    ) -> Result<GraphRelation> {
        compare_data(self, data1, data2, format1, format2, base1, base2, reader_mode, mode)
    }

    fn diff_data(
        &self,
        data1: Option<&InputSpec>,
        data2: &InputSpec,
        format1: Option<&DataFormat>,
        format2: Option<&DataFormat>,
        base1: Option<&str>,
        base2: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        mode: Option<&SubgraphMode>,
        exact_search_limit: Option<usize>,
    ) -> Result<DataDiff> {
        diff_data(
            self,
            data1,
            data2,
            format1,
            format2,
            base1,
            base2,
            reader_mode,
            mode,
            exact_search_limit,
        )
    }

    fn dereference(&mut self, uri: &str, reader_mode: Option<&DataReaderMode>, merge: Option<bool>) -> Result<()> {
        dereference(self, uri, reader_mode, merge)
    }
}

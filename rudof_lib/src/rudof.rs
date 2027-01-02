#[cfg(feature = "dctap")]
use crate::api::dctap::builders::{LoadDctapBuilder, ResetDctapBuilder, SerializeDctapBuilder};
#[cfg(not(target_family = "wasm"))]
use crate::api::generation::builders::GenerateDataBuilder;
#[cfg(all(feature = "pg-db", not(target_family = "wasm")))]
use crate::api::pg_db::builders::{
    ConnectPgDbBuilder, LoadPgDbBuilder, PgDbDdlBuilder, QueryCypherBuilder, ResetPgDbConnectionBuilder,
};
#[cfg(feature = "pgschema")]
use crate::api::pgschema::builders::{
    LoadPgSchemaBuilder, LoadTypemapBuilder, PgSchemaValidationBuilder, ResetPgSchemaBuilder,
    ResetPgSchemaValidationBuilder, ResetTypemapBuilder, SerializePgSchemaBuilder,
    SerializePgSchemaValidationResultsBuilder,
};
#[cfg(feature = "rdf-config")]
use crate::api::rdf_config::builders::{LoadRdfConfigBuilder, ResetRdfConfigBuilder, SerializeRdfConfigBuilder};
use crate::api::shacl::implementations::LoadedShapes;
#[cfg(not(target_family = "wasm"))]
use crate::formats::GenerationSchemaFormat;
use crate::{
    RudofConfig,
    api::{
        core::{
            CoreOperations,
            builders::{ConfigBuilder, ResetAllBuilder, UpdateConfigBuilder, VersionBuilder},
        },
        data::builders::{
            AddTripleBuilder, AddTriplesBuilder, BeginStagingBuilder, CommitStagingBuilder, CompareDataBuilder,
            DereferenceBuilder, ListEndpointsBuilder, LoadDataBuilder, LoadServiceDescriptionBuilder,
            NodeNeighborhoodBuilder, RemoveTripleBuilder, RemoveTriplesBuilder, ResetDataBuilder,
            ResetServiceDescriptionBuilder, RollbackStagingBuilder, SerializeDataBuilder,
            SerializeServiceDescriptionBuilder, ShowNodeInfoBuilder, StagingBuilder, StagingDepthBuilder,
            TriplesBuilder,
        },
        map_state::builders::{LoadMapStateBuilder, SerializeMapStateBuilder},
        materialize::builders::MaterializeBuilder,
        prefixes::builders::{
            AddPrefixBuilder, CopyPrefixBuilder, PrefixesBuilder, RemovePrefixBuilder, RenamePrefixBuilder,
        },
        query::builders::{
            LoadSparqlQueryBuilder, ResetQueryResultsBuilder, ResetSparqlQueryBuilder, RunQueryBuilder,
            SerializeQueryResultsBuilder, SerializeSparqlQueryBuilder,
        },
        rules::builders::{InferBuilder, LoadRulesBuilder, ResetRulesBuilder, SerializeInferenceBuilder},
        shacl::builders::{
            InferShaclBuilder, LoadShaclShapesBuilder, ResetShaclBuilder, ResetShaclShapesBuilder,
            SerializeShaclInferenceBuilder, SerializeShaclShapesBuilder, SerializeShaclValidationResultsBuilder,
            ValidateShaclBuilder,
        },
        shex::builders::{
            AddNodeShapeToShapemapBuilder, CheckShexSchemaBuilder, CompileShexSchemaToFileBuilder,
            EvaluateShExPathBuilder, LoadShapemapBuilder, LoadShexSchemaBuilder, LoadShexSchemaPrecompiledBuilder,
            ResetShapemapBuilder, ResetShexBuilder, ResetShexSchemaBuilder, SerializeShapemapBuilder,
            SerializeShexSchemaBuilder, SerializeShexValidationResultsBuilder, ValidateShexBuilder,
        },
    },
    errors::{RudofError, ShExError},
    formats::{BackendSpec, InputSpec},
    types::{Data, QueryResult, StagingFrame},
};
#[cfg(feature = "comparison")]
use crate::{
    api::comparison::builders::ShowSchemaComparisonBuilder,
    formats::{ComparisonFormat, ComparisonMode},
};
#[cfg(feature = "conversion")]
use crate::{
    api::conversion::builders::ShowSchemaConversionBuilder,
    formats::{ConversionFormat, ConversionMode, ResultConversionFormat, ResultConversionMode},
};
#[cfg(feature = "dctap")]
use dctap::DCTap as DCTAP;
#[cfg(feature = "pgschema")]
use pgschema::{pgs::PropertyGraphSchema, type_map::TypeMap, validation_result::ValidationResult};
use prefixmap::PrefixMap;
#[cfg(feature = "rdf-config")]
use rdf_config::RdfConfigModel;
use rudof_rdf::rdf_core::query::SparqlQuery;
#[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
use rudof_rdf::rdf_impl::OxigraphEndpoint;
use rudof_rdf_sink::RdfSink;
use rudof_rl::RuleSetIR;
use serde::Serialize;
use shacl::ir::IRSchema;
use shacl::validator::report::ValidationReport;
use shex_ast::ir::external_resolver::{
    ExternalResolverInfo, ExternalShapeResolverRegistry, available_external_resolvers, resolver_from_spec,
};
use shex_ast::ir::schema_ir::SchemaIR as ShExSchemaIR;
use shex_ast::shapemap::{QueryShapeMap, ResultShapeMap};
use shex_ast::{Schema as ShExSchema, ir::map_state::MapState};
use shex_validation::Validator as ShExValidator;
use sparql_service::ServiceDescription;
use std::io;
use std::path::Path;
use std::path::PathBuf;

/// Typedef for `Result` returned by Rudof operations, where errors are boxed into `RudofError`.
/// Allows easier error handling across library-specific subsystems.
pub type Result<T> = std::result::Result<T, RudofError>;

/// A short summary of the RDF or PG data loaded into a [`Rudof`], returned by
/// [`Rudof::data_stats`].
#[derive(Debug, Clone, Copy)]
pub enum DataStats {
    /// The triples of the default graph, and the number of named graphs of data in memory.
    Rdf {
        triples: usize,
        named_graphs: usize,
    },
    Pg {
        nodes: usize,
        edges: usize,
    },
}

/// Connection info for a property graph database, set by
/// [`Rudof::connect_pg_db`] and consumed by [`Rudof::load_pg_db`]/
/// [`Rudof::query_cypher`] when no explicit override is given.
///
/// Holds only the information needed to open a connection, not a live
/// handle: `lbug::Connection<'a>` borrows its `Database`, so each operation
/// opens (and drops) its own short-lived connection rather than keeping one
/// open across calls -- matching how the CLI's `connect`/`load`/`query`
/// commands already behaved before this state existed.
#[derive(Debug, Clone)]
pub struct PgDbConnection {
    pub engine: BackendSpec,
    pub path: PathBuf,
    pub read_only: bool,
}

/// Information about a database reported by [`Rudof::connect_pg_db`].
#[derive(Debug, Clone)]
pub struct PgDbInfo {
    pub storage_version: u64,
    pub library_source: String,
}

/// The result of a Cypher query run by [`Rudof::query_cypher`].
///
/// Row values are serialized to JSON rather than exposed as `lbug`'s own
/// value type, so this is independently useful (and, via `serde`, directly
/// convertible to a native Python object) without leaking a `lbug`-specific
/// type across the public API.
#[derive(Debug, Clone, Serialize)]
pub struct CypherQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub compiling_time_ms: f64,
    pub execution_time_ms: f64,
}

/// The central `Rudof` struct acts as the main context and state machine.
///
/// It encapsulates everything needed for operations, holding references to currently loaded data, schemas
/// and processing results.
#[derive(Debug)]
pub struct Rudof {
    /// Version of Rudof
    pub(crate) version: String,

    /// Current configuration
    pub(crate) config: RudofConfig,

    /// Current Data
    pub(crate) data: Option<Data>,

    /// Current SHACL Schema Internal Representation
    pub(crate) shacl_shapes: Option<LoadedShapes>,

    /// Current SHACL validation results
    pub(crate) shacl_validation_results: Option<ValidationReport>,

    /// Current ShEx Schema
    pub(crate) shex_schema: Option<ShExSchema>,

    /// ShEx Schema Internal Representation
    pub(crate) shex_schema_ir: Option<ShExSchemaIR>,

    /// Current Shape Map
    pub(crate) shapemap: Option<QueryShapeMap>,

    /// Current ShEx validator. It holds the compiled schema and the validator which can be reused several times if needed
    pub(crate) shex_validator: Option<ShExValidator>,

    /// Current ShEx validation results
    pub(crate) shex_validation_results: Option<ResultShapeMap>,

    /// Current PGSchema
    #[cfg(feature = "pgschema")]
    pub(crate) pg_schema: Option<PropertyGraphSchema>,

    /// Current typemap
    #[cfg(feature = "pgschema")]
    pub(crate) typemap: Option<TypeMap>,

    /// Current PGSchema validation results
    #[cfg(feature = "pgschema")]
    pub(crate) pg_schema_validation_results: Option<ValidationResult>,

    /// Connection info for a property graph database, set by `connect_pg_db`
    pub(crate) pg_db_connection: Option<PgDbConnection>,

    /// Current SPARQL query, loaded by `sparql` (show) or `query -q` (load + run)
    pub(crate) sparql_query: Option<SparqlQuery>,

    /// Current query results
    pub(crate) query_results: Option<QueryResult>,

    /// Current DCTAP
    #[cfg(feature = "dctap")]
    pub(crate) dctap: Option<DCTAP>,

    /// Current Service Description
    pub(crate) service_description: Option<ServiceDescription>,

    /// Current rdf_config model
    #[cfg(feature = "rdf-config")]
    pub(crate) rdf_config: Option<RdfConfigModel>,

    /// Current map state for ShEx validation used by Map Semantic Actions and materialize option
    pub(crate) map_state: Option<MapState>,

    /// Current SPARQL 1.2 RL rule set, compiled
    pub(crate) rules: Option<RuleSetIR>,

    /// Open staging frames, innermost last. Empty when nothing is staged: every
    /// change to `data` is then applied for good, as it was before staging existed.
    pub(crate) staging: Vec<StagingFrame>,

    /// Current list of prefix map declarations. These prefix map declarations will be assumed and prepended by default to RDF data, SPARQL queries, ShEx schemas and SHACL shapes to facilitate handling prefixes
    pub(crate) prefixes: Option<PrefixMap>,
}

impl Rudof {
    // ========================================================================
    // RudofCore methods
    // ========================================================================

    /// Create a new `Rudof` instance from the provided `RudofConfig`.
    ///
    /// # Parameters
    /// - `config`: `Rudof` configuration settings (`RudofConfig`).
    pub fn new(config: RudofConfig) -> Self {
        <Self as CoreOperations>::new(config)
    }

    /// Returns a `VersionBuilder` for retrieving Rudof's version.
    pub fn version<'a>(&'a self) -> VersionBuilder<'a> {
        VersionBuilder::new(self)
    }

    /// Returns a `ConfigBuilder` that exposes the current `RudofConfig`.
    pub fn config<'a>(&'a self) -> ConfigBuilder<'a> {
        ConfigBuilder::new(self)
    }

    /// Returns an `UpdateConfigBuilder` to replace/update the current config.
    ///
    /// # Parameters
    /// - `config`: new configuration to replace the current one.
    pub fn update_config<'a>(&'a mut self, config: RudofConfig) -> UpdateConfigBuilder<'a> {
        UpdateConfigBuilder::new(self, config)
    }

    /// Returns a `ResetAllBuilder` that resets all runtime state in `Rudof`.
    pub fn reset_all<'a>(&'a mut self) -> ResetAllBuilder<'a> {
        ResetAllBuilder::new(self)
    }

    // ========================================================================
    // External-shape resolver management
    // ========================================================================

    /// Register an external-shape resolver from a spec string.
    ///
    /// The spec follows the grammar `<kind>[:<arg>]`. Built-in kinds:
    /// - `reject-all` — reject any EXTERNAL shape not handled by an earlier resolver.
    /// - `schema:<path>` — substitute EXTERNAL shape declarations using a ShEx file at `<path>`.
    ///
    /// Resolvers are prepended to the chain, so the most recently added is consulted first.
    /// Use [`Self::list_external_resolvers`] to enumerate the built-in kinds.
    pub fn add_external_resolver(&mut self, spec: &str) -> Result<()> {
        let resolver = resolver_from_spec(spec).map_err(|e| ShExError::InvalidExternalResolverSpec {
            spec: spec.to_owned(),
            error: e.to_string(),
        })?;
        let vc = self
            .config
            .shex_validator()
            .clone()
            .with_external_resolver_arc(resolver);
        self.config = std::mem::take(&mut self.config).with_shex_validator(vc);
        Ok(())
    }

    /// Reset the external-shape resolver chain to the default
    /// (only `RejectAllExternalResolver`).
    pub fn clear_external_resolvers(&mut self) {
        let vc = self
            .config
            .shex_validator()
            .clone()
            .with_external_shape_resolver_registry(ExternalShapeResolverRegistry::default());
        self.config = std::mem::take(&mut self.config).with_shex_validator(vc);
    }

    /// Enumerate the built-in external-shape resolver kinds. Each entry
    /// describes a `name`, a one-line `description`, and the `spec_syntax`
    /// accepted by [`Self::add_external_resolver`].
    pub fn list_external_resolvers() -> Vec<ExternalResolverInfo> {
        available_external_resolvers()
    }

    // ========================================================================
    // DataOperations methods
    // ========================================================================

    /// Returns a `LoadDataBuilder` to load RDF or PG data into `Rudof`'s state.
    pub fn load_data<'a>(&'a mut self) -> LoadDataBuilder<'a> {
        LoadDataBuilder::new(self)
    }

    /// Returns a `SerializeDataBuilder` that writes the currently-loaded data to the given `writer` (any `io::Write`).
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized data (e.g., file, stdout, in-memory buffer).
    pub fn serialize_data<'a, W: io::Write>(&'a mut self, writer: &'a mut W) -> SerializeDataBuilder<'a, W> {
        SerializeDataBuilder::new(self, writer)
    }

    /// Returns a `LoadMapStateBuilder` to load a MapState from a JSON file at `path`.
    ///
    /// # Parameters
    /// - `path`: filesystem path to the JSON-encoded MapState file.
    pub fn load_map_state<'a>(&'a mut self, path: &'a Path) -> LoadMapStateBuilder<'a> {
        LoadMapStateBuilder::new(self, path)
    }

    pub fn serialize_map_state<'a, W: io::Write>(&'a mut self, writer: &'a mut W) -> SerializeMapStateBuilder<'a, W> {
        SerializeMapStateBuilder::new(self, writer)
    }

    /// Returns a `MaterializeBuilder` to generate an RDF graph from the current
    /// ShEx schema and Map semantic-action state.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized RDF graph.
    pub fn materialize<'a, W: io::Write>(&'a self, writer: &'a mut W) -> MaterializeBuilder<'a, W> {
        MaterializeBuilder::new(self, writer)
    }

    // ========================================================================
    // RulesOperations methods
    // ========================================================================

    /// Returns a `LoadRulesBuilder` to load and compile a SPARQL 1.2 RL rule set.
    ///
    /// # Parameters
    /// - `rules`: input specification of the rule set.
    pub fn load_rules<'a>(&'a mut self, rules: &'a InputSpec) -> LoadRulesBuilder<'a> {
        LoadRulesBuilder::new(self, rules)
    }

    /// Returns an `InferBuilder` that applies the loaded rule set to the loaded data and
    /// pushes the inferred triples into `sink`.
    ///
    /// # Parameters
    /// - `sink`: destination of the inferred triples. The caller finishes it.
    pub fn infer<'a>(&'a self, sink: &'a mut dyn RdfSink) -> InferBuilder<'a> {
        InferBuilder::new(self, sink)
    }

    /// Returns a `SerializeInferenceBuilder` that infers the triples like [`Self::infer`] and
    /// writes them to `writer` in an RDF format.
    ///
    /// # Parameters
    /// - `writer`: output target for the inferred triples.
    pub fn serialize_inference<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeInferenceBuilder<'a, W> {
        SerializeInferenceBuilder::new(self, writer)
    }

    /// Returns a `ResetRulesBuilder` that forgets the loaded rule set.
    pub fn reset_rules<'a>(&'a mut self) -> ResetRulesBuilder<'a> {
        ResetRulesBuilder::new(self)
    }

    /// Whether a rule set is loaded.
    pub fn has_rules(&self) -> bool {
        self.rules.is_some()
    }

    /// Returns a `ResetDataBuilder` to clear loaded data from `Rudof`.
    pub fn reset_data<'a>(&'a mut self) -> ResetDataBuilder<'a> {
        ResetDataBuilder::new(self)
    }

    /// Returns a `LoadServiceDescriptionBuilder` to load a service description described by `service` (`InputSpec`).
    ///
    /// # Parameters
    /// - `service`: input specification for the service description.
    pub fn load_service_description<'a>(&'a mut self, service: &'a InputSpec) -> LoadServiceDescriptionBuilder<'a> {
        LoadServiceDescriptionBuilder::new(self, service)
    }

    /// Returns a `SerializeServiceDescriptionBuilder` to write the currentservice description to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized service description.
    pub fn serialize_service_description<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> SerializeServiceDescriptionBuilder<'a, W> {
        SerializeServiceDescriptionBuilder::new(self, writer)
    }

    /// Returns a `ResetServiceDescriptionBuilder` to clear any loaded service description from the internal state.
    pub fn reset_service_description<'a>(&'a mut self) -> ResetServiceDescriptionBuilder<'a> {
        ResetServiceDescriptionBuilder::new(self)
    }

    /// Returns a `ShowNodeInfoBuilder` that writes structural inspection information
    /// about the given `node` (within the loaded data) to `writer`.
    ///
    /// # Parameters
    /// - `node`: the IRI or ID of the node to inspect.
    /// - `writer`: output target for the formatted node information.
    pub fn show_node_info<'a, W: io::Write>(
        &'a mut self,
        node: &'a str,
        writer: &'a mut W,
    ) -> ShowNodeInfoBuilder<'a, W> {
        ShowNodeInfoBuilder::new(self, node, writer)
    }

    /// Returns a `NodeNeighborhoodBuilder` that iterates lazily over the arcs around
    /// the given `node` (within the loaded data), without rendering them.
    ///
    /// # Parameters
    /// - `node`: the IRI or ID of the node to inspect.
    pub fn node_neighborhood<'a>(&'a self, node: &'a str) -> NodeNeighborhoodBuilder<'a> {
        NodeNeighborhoodBuilder::new(self, node)
    }

    /// Returns an `AddTripleBuilder` that adds a triple to the loaded data.
    ///
    /// The terms are written as text, in the syntax the rest of the API accepts:
    /// `<http://example.org/alice>`, `ex:alice`, `_:b1`, `"Alice"`, `"Alice"@en`,
    /// `23`, `"23"^^xsd:integer`.
    ///
    /// # Parameters
    /// - `subject`: an IRI or a blank node.
    /// - `predicate`: an IRI.
    /// - `object`: an IRI, a blank node or a literal.
    pub fn add_triple<'a>(&'a mut self, subject: &'a str, predicate: &'a str, object: &'a str) -> AddTripleBuilder<'a> {
        AddTripleBuilder::new(self, subject, predicate, object)
    }

    /// Returns a `RemoveTripleBuilder` that removes a triple from the loaded data.
    ///
    /// # Parameters
    /// As [`add_triple`](Self::add_triple).
    pub fn remove_triple<'a>(
        &'a mut self,
        subject: &'a str,
        predicate: &'a str,
        object: &'a str,
    ) -> RemoveTripleBuilder<'a> {
        RemoveTripleBuilder::new(self, subject, predicate, object)
    }

    /// Returns an `AddTriplesBuilder` that adds several triples to the loaded data in
    /// one operation.
    ///
    /// The terms of each triple are written as in [`add_triple`](Self::add_triple).
    /// Every triple is parsed before any of them is added, so a batch holding a triple
    /// that cannot be parsed changes nothing.
    pub fn add_triples<'a>(&'a mut self, triples: &'a [(&'a str, &'a str, &'a str)]) -> AddTriplesBuilder<'a> {
        AddTriplesBuilder::new(self, triples)
    }

    /// Returns a `RemoveTriplesBuilder` that removes several triples from the loaded
    /// data in one operation.
    ///
    /// # Parameters
    /// As [`add_triples`](Self::add_triples).
    pub fn remove_triples<'a>(&'a mut self, triples: &'a [(&'a str, &'a str, &'a str)]) -> RemoveTriplesBuilder<'a> {
        RemoveTriplesBuilder::new(self, triples)
    }

    /// Returns a `BeginStagingBuilder` that opens a staging frame over the loaded
    /// data, so that the changes made from then on can be kept or discarded.
    ///
    /// Only the data is staged: the loaded schemas and the rest of the session are
    /// left alone by a commit and by a rollback alike. See
    /// [`DataOperations::begin_staging`](crate::api::data::DataOperations::begin_staging).
    ///
    /// Prefer [`staging`](Self::staging), which closes the frame on its own, to
    /// calling this and `commit_staging`/`rollback_staging` by hand.
    pub fn begin_staging<'a>(&'a mut self) -> BeginStagingBuilder<'a> {
        BeginStagingBuilder::new(self)
    }

    /// Returns a `CommitStagingBuilder` that keeps what the innermost open staging
    /// frame staged, closing it.
    pub fn commit_staging<'a>(&'a mut self) -> CommitStagingBuilder<'a> {
        CommitStagingBuilder::new(self)
    }

    /// Returns a `RollbackStagingBuilder` that discards what the innermost open
    /// staging frame staged, closing it and putting the loaded data back.
    pub fn rollback_staging<'a>(&'a mut self) -> RollbackStagingBuilder<'a> {
        RollbackStagingBuilder::new(self)
    }

    /// Returns a `StagingBuilder` that opens a staging frame over the loaded data and
    /// hands back the guard that closes it: dropping the guard rolls the frame back
    /// unless it was committed.
    pub fn staging<'a>(&'a mut self) -> StagingBuilder<'a> {
        StagingBuilder::new(self)
    }

    /// Returns a `StagingDepthBuilder` that reports how many staging frames are open.
    pub fn staging_depth<'a>(&'a self) -> StagingDepthBuilder<'a> {
        StagingDepthBuilder::new(self)
    }

    /// Returns a `TriplesBuilder` that iterates over the triples of the loaded data
    /// matching a pattern.
    ///
    /// Every position left unset matches any term, so the builder with none of them
    /// set walks the whole graph.
    pub fn triples<'a>(&'a self) -> TriplesBuilder<'a> {
        TriplesBuilder::new(self)
    }

    /// Returns a `CompareDataBuilder` that compares two RDF graphs up to blank
    /// node renaming: isomorphic, equivalent, subgraph, supergraph or different.
    ///
    /// The graphs are read from `data1` and `data2`; the loaded data is not used.
    pub fn compare_data<'a>(&'a self, data1: &'a InputSpec, data2: &'a InputSpec) -> CompareDataBuilder<'a> {
        CompareDataBuilder::new(self, Some(data1), data2)
    }

    /// Returns a `CompareDataBuilder` that compares the loaded RDF data (which
    /// must be an in-memory graph) with the graph read from `other`. The loaded
    /// data is the first graph, so `Subgraph` means it is contained in `other`.
    pub fn compare_loaded_data<'a>(&'a self, other: &'a InputSpec) -> CompareDataBuilder<'a> {
        CompareDataBuilder::new(self, None, other)
    }

    /// Returns a `ListEndpointsBuilder` that enumerates known endpoints.
    pub fn list_endpoints<'a>(&'a mut self) -> ListEndpointsBuilder<'a> {
        ListEndpointsBuilder::new(self)
    }

    /// Number of HTTP requests sent so far to the SPARQL endpoints in use as the
    /// current data (0 when the data is not an endpoint). Counts every request,
    /// retries included, since the endpoint was selected.
    pub fn endpoint_request_count(&self) -> u64 {
        #[cfg(any(not(target_family = "wasm"), feature = "jspi"))]
        if let Some(Data::RDFData(rdf_data)) = self.data.as_ref() {
            return rdf_data
                .use_endpoints()
                .values()
                .map(OxigraphEndpoint::request_count)
                .sum();
        }
        0
    }

    /// Returns whether RDF or PG data is currently loaded in `Rudof`'s state.
    pub fn has_data(&self) -> bool {
        self.data.is_some()
    }

    /// Returns a short summary of the RDF or PG data currently loaded, if any.
    ///
    /// This exists for callers (e.g. the interactive shell) that just want
    /// counts rather than the whole loaded value, which isn't part of this
    /// crate's public API.
    pub fn data_stats(&self) -> Option<DataStats> {
        match self.data.as_ref()? {
            Data::RDFData(rdf) => Some(DataStats::Rdf {
                triples: rdf.all_triples().map(Iterator::count).unwrap_or(0),
                named_graphs: rdf
                    .backend()
                    .as_in_memory()
                    .map_or(0, |graph| graph.graph_names().len()),
            }),
            #[cfg(feature = "pgschema")]
            Data::PGData(pg) => Some(DataStats::Pg {
                nodes: pg.node_count(),
                edges: pg.edge_count(),
            }),
        }
    }

    /// Returns whether a SPARQL query is currently loaded, regardless of
    /// whether it has been run yet (e.g. loaded by `sparql`, which only
    /// loads and shows, without running).
    pub fn has_sparql_query(&self) -> bool {
        self.sparql_query.is_some()
    }

    /// Returns the currently loaded ShEx schema, if any.
    pub fn shex_schema(&self) -> Option<&ShExSchema> {
        self.shex_schema.as_ref()
    }

    /// Returns the number of shapes (including any pulled in via imports) in
    /// the currently compiled ShEx `SchemaIR`, or `None` if no ShEx schema is
    /// loaded. Available regardless of whether the schema was parsed from
    /// source or loaded from a precompiled cache -- unlike [`Self::shex_schema`],
    /// which needs the parsed AST.
    pub fn shex_schema_shapes_count(&self) -> Option<usize> {
        self.shex_schema_ir.as_ref().map(ShExSchemaIR::total_shapes_count)
    }

    /// Returns the currently loaded SHACL shapes, if any.
    pub fn shacl_shapes(&self) -> Option<&IRSchema> {
        self.shacl_shapes.as_deref()
    }

    /// Returns the currently loaded DCTAP model, if any.
    #[cfg(feature = "dctap")]
    pub fn dctap(&self) -> Option<&DCTAP> {
        self.dctap.as_ref()
    }

    /// Returns the currently loaded PGSchema, if any.
    #[cfg(feature = "pgschema")]
    pub fn pg_schema(&self) -> Option<&PropertyGraphSchema> {
        self.pg_schema.as_ref()
    }

    /// Returns the currently loaded SPARQL service description, if any.
    pub fn service_description(&self) -> Option<&ServiceDescription> {
        self.service_description.as_ref()
    }

    /// Returns a `DereferenceBuilder` to fetch `uri` over HTTP(S) — content-negotiating
    /// for an RDF serialization and following redirects — and merge the result into
    /// `Rudof`'s state.
    ///
    /// # Parameters
    /// - `uri`: the absolute IRI to dereference.
    pub fn dereference<'a>(&'a mut self, uri: &'a str) -> DereferenceBuilder<'a> {
        DereferenceBuilder::new(self, uri)
    }

    // ========================================================================
    // ShExOperations methods
    // ========================================================================

    /// Returns a `LoadShexSchemaBuilder` to load a ShEx schema from `schema` (`InputSpec`) into the internal state.
    ///
    /// # Parameters
    /// - `schema`: input specification for the ShEx schema to load.
    pub fn load_shex_schema<'a>(&'a mut self, schema: &'a InputSpec) -> LoadShexSchemaBuilder<'a> {
        LoadShexSchemaBuilder::new(self, schema)
    }

    /// Returns a `CheckShexSchemaBuilder` to perform syntactic/semantic checks on a ShEx schema described by `schema` and write results to
    /// `writer`.
    ///
    /// # Parameters
    /// - `schema`: input specification for the ShEx schema to check.
    /// - `writer`: output target for the check results.
    pub fn check_shex_schema<'a, W: io::Write>(
        &'a self,
        schema: &'a InputSpec,
        writer: &'a mut W,
    ) -> CheckShexSchemaBuilder<'a, W> {
        CheckShexSchemaBuilder::new(self, schema, writer)
    }

    /// Returns a `SerializeShexSchemaBuilder` that writes the currently loaded ShEx schema to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized ShEx schema.
    pub fn serialize_shex_schema<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeShexSchemaBuilder<'a, W> {
        SerializeShexSchemaBuilder::new(self, writer)
    }

    /// Returns a `ResetShexSchemaBuilder` to clear the currently-loaded ShEx schema from state.
    pub fn reset_shex_schema<'a>(&'a mut self) -> ResetShexSchemaBuilder<'a> {
        ResetShexSchemaBuilder::new(self)
    }

    /// Returns an `EvaluateShExPathBuilder` that evaluates a
    /// [ShExPath](https://shexspec.github.io/spec/ShExPath) against the loaded ShEx schema.
    ///
    /// # Parameters
    /// - `path`: the ShExPath to evaluate, written with the prefixes and base of the schema.
    pub fn evaluate_shex_path<'a>(&'a self, path: &'a str) -> EvaluateShExPathBuilder<'a> {
        EvaluateShExPathBuilder::new(self, path)
    }

    /// Returns a `CompileShexSchemaToFileBuilder` that writes the currently loaded
    /// ShEx `SchemaIR` to `writer` as a precompiled cache.
    ///
    /// # Parameters
    /// - `writer`: output target for the cache bytes.
    pub fn compile_shex_schema_to_file<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> CompileShexSchemaToFileBuilder<'a, W> {
        CompileShexSchemaToFileBuilder::new(self, writer)
    }

    /// Returns a `LoadShexSchemaPrecompiledBuilder` to load a precompiled
    /// ShEx `SchemaIR` cache from `schema` (`InputSpec`).
    ///
    /// # Parameters
    /// - `schema`: input specification pointing at the cache.
    pub fn load_shex_schema_precompiled<'a>(
        &'a mut self,
        schema: &'a InputSpec,
    ) -> LoadShexSchemaPrecompiledBuilder<'a> {
        LoadShexSchemaPrecompiledBuilder::new(self, schema)
    }

    /// Returns a `LoadShapemapBuilder` to load a ShEx shapemap from `shapemap` (`InputSpec`).
    ///
    /// # Parameters
    /// - `shapemap`: input specification for the ShEx shapemap to load.
    pub fn load_shapemap<'a>(&'a mut self, shapemap: &'a InputSpec) -> LoadShapemapBuilder<'a> {
        LoadShapemapBuilder::new(self, shapemap)
    }

    /// Returns an `AddNodeShapeToShapemapBuilder` to add a node/shape association to the shapemap.
    ///
    /// Creates the shapemap if none is currently loaded.
    ///
    /// # Parameters
    /// - `node`: node selector string (e.g. `<http://example.org/node>`).
    pub fn add_node_shape_to_shapemap<'a>(&'a mut self, node: &'a str) -> AddNodeShapeToShapemapBuilder<'a> {
        AddNodeShapeToShapemapBuilder::new(self, node)
    }

    /// Returns a `SerializeShapemapBuilder` that writes the current shapemap to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized shapemap.
    pub fn serialize_shapemap<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeShapemapBuilder<'a, W> {
        SerializeShapemapBuilder::new(self, writer)
    }

    /// Returns a `ResetShapemapBuilder` to clear the stored shapemap.
    pub fn reset_shapemap<'a>(&'a mut self) -> ResetShapemapBuilder<'a> {
        ResetShapemapBuilder::new(self)
    }

    /// Returns a `ValidateShexBuilder` to run ShEx validation using the currently-loaded schema, shapemap and data.
    pub fn validate_shex<'a>(&'a mut self) -> ValidateShexBuilder<'a> {
        ValidateShexBuilder::new(self)
    }

    /// Returns a `SerializeShexValidationResultsBuilder` to write ShEx validation results to `writer`.
    pub fn serialize_shex_validation_results<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> SerializeShexValidationResultsBuilder<'a, W> {
        SerializeShexValidationResultsBuilder::new(self, writer)
    }

    /// Returns the result of the most recent `validate_shex()` call, if any.
    pub fn shex_validation_results(&self) -> Option<&ResultShapeMap> {
        self.shex_validation_results.as_ref()
    }

    /// Returns the result of the most recent `validate_shacl()` call, if any.
    pub fn shacl_validation_results(&self) -> Option<&ValidationReport> {
        self.shacl_validation_results.as_ref()
    }

    /// Returns the result of the most recent `validate_pgschema()` call, if any.
    #[cfg(feature = "pgschema")]
    pub fn pgschema_validation_results(&self) -> Option<&ValidationResult> {
        self.pg_schema_validation_results.as_ref()
    }

    /// Returns a `ResetShexBuilder` to clear ShEx validation state and results.
    pub fn reset_shex<'a>(&'a mut self) -> ResetShexBuilder<'a> {
        ResetShexBuilder::new(self)
    }

    // ========================================================================
    // ShaclOperations methods
    // ========================================================================

    /// Returns a `LoadShaclShapesBuilder` to load SHACL shapes into the internal state.
    pub fn load_shacl_shapes<'a>(&'a mut self) -> LoadShaclShapesBuilder<'a> {
        LoadShaclShapesBuilder::new(self)
    }

    /// Returns a `SerializeShaclShapesBuilder` that writes loaded SHACL shapes to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized SHACL shapes.
    pub fn serialize_shacl_shapes<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeShaclShapesBuilder<'a, W> {
        SerializeShaclShapesBuilder::new(self, writer)
    }

    /// Returns a `ResetShaclShapesBuilder` to clear loaded SHACL shapes.
    pub fn reset_shacl_shapes<'a>(&'a mut self) -> ResetShaclShapesBuilder<'a> {
        ResetShaclShapesBuilder::new(self)
    }

    /// Returns an `InferShaclBuilder` that executes the SHACL 1.2 inference rules of the loaded
    /// shapes on the loaded data and pushes the inferred triples into `sink`.
    ///
    /// # Parameters
    /// - `sink`: destination of the inferred triples. The caller finishes it.
    pub fn infer_shacl<'a>(&'a self, sink: &'a mut dyn RdfSink) -> InferShaclBuilder<'a> {
        InferShaclBuilder::new(self, sink)
    }

    /// Returns a `SerializeShaclInferenceBuilder` that infers the triples like
    /// [`Self::infer_shacl`] and writes them to `writer` in an RDF format.
    ///
    /// # Parameters
    /// - `writer`: output target for the inferred triples.
    pub fn serialize_shacl_inference<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> SerializeShaclInferenceBuilder<'a, W> {
        SerializeShaclInferenceBuilder::new(self, writer)
    }

    /// Returns a `ValidateShaclBuilder` to perform SHACL validation on the
    /// currently-loaded shapes and data.
    pub fn validate_shacl<'a>(&'a mut self) -> ValidateShaclBuilder<'a> {
        ValidateShaclBuilder::new(self)
    }

    /// Returns a `SerializeShaclValidationResultsBuilder` to write SHACL
    /// validation results to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized SHACL validation results.
    pub fn serialize_shacl_validation_results<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> SerializeShaclValidationResultsBuilder<'a, W> {
        SerializeShaclValidationResultsBuilder::new(self, writer)
    }

    /// Returns a `ResetShaclBuilder` to clear SHACL validation
    /// results from the internal state.
    pub fn reset_shacl<'a>(&'a mut self) -> ResetShaclBuilder<'a> {
        ResetShaclBuilder::new(self)
    }

    // ========================================================================
    // QueryOperations methods
    // ========================================================================

    /// Returns a `LoadSparqlQueryBuilder` to load a SPARQL query into state
    /// from `query` (`InputSpec`).
    ///
    /// # Parameters
    /// - `query`: input specification for the SPARQL query to load.
    pub fn load_sparql_query<'a>(&'a mut self, query: &'a InputSpec) -> LoadSparqlQueryBuilder<'a> {
        LoadSparqlQueryBuilder::new(self, query)
    }

    /// Returns a `SerializeSparqlQueryBuilder` that writes the
    /// currently-loaded query to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized SPARQL query.
    pub fn serialize_sparql_query<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeSparqlQueryBuilder<'a, W> {
        SerializeSparqlQueryBuilder::new(self, writer)
    }

    /// Returns a `ResetSparqlQueryBuilder` to clear the stored query.
    pub fn reset_sparql_query<'a>(&'a mut self) -> ResetSparqlQueryBuilder<'a> {
        ResetSparqlQueryBuilder::new(self)
    }

    /// Returns a `RunQueryBuilder` to execute the currently-loaded SPARQL
    /// query against the loaded data.
    pub fn run_query<'a>(&'a mut self) -> RunQueryBuilder<'a> {
        RunQueryBuilder::new(self)
    }

    /// Returns a `SerializeQueryResultsBuilder` that writes query results
    /// to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized query results.
    pub fn serialize_query_results<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> SerializeQueryResultsBuilder<'a, W> {
        SerializeQueryResultsBuilder::new(self, writer)
    }

    /// Returns a `ResetQueryResultsBuilder` to clear stored query results.
    pub fn reset_query_results<'a>(&'a mut self) -> ResetQueryResultsBuilder<'a> {
        ResetQueryResultsBuilder::new(self)
    }

    /// Returns the results of the most recent `run_query()` call, if any.
    pub fn query_results(&self) -> Option<&QueryResult> {
        self.query_results.as_ref()
    }

    // ========================================================================
    // ComparisonOperations methods
    // ========================================================================

    /// Returns a `ShowSchemaComparisonBuilder` to compare two schemas.
    ///
    /// - `schema1`/`schema2`: input specifications for both schemas.
    /// - `format1`/`format2`: formats for the inputs.
    /// - `mode1`/`mode2`: types for the comparison.
    /// - `writer`: output target for the comparison report.
    #[cfg(feature = "comparison")]
    pub fn show_schema_comparison<'a, W: io::Write>(
        &'a mut self,
        schema1: &'a InputSpec,
        schema2: &'a InputSpec,
        format1: &'a ComparisonFormat,
        format2: &'a ComparisonFormat,
        mode1: &'a ComparisonMode,
        mode2: &'a ComparisonMode,
        writer: &'a mut W,
    ) -> ShowSchemaComparisonBuilder<'a, W> {
        ShowSchemaComparisonBuilder::new(self, schema1, schema2, format1, format2, mode1, mode2, writer)
    }

    // ========================================================================
    // ConversionOperations methods
    // ========================================================================

    /// Returns a `ShowSchemaConversionBuilder` to convert a schema between
    /// formats or representations.
    ///
    /// - `schema`: input specification
    /// - `input_mode`/`output_mode`: types for the conversion
    /// - `input_format`/`output_format`: concrete format choices
    /// - `writer`: output target for the converted schema/result
    #[cfg(feature = "conversion")]
    pub fn show_schema_conversion<'a, W: io::Write>(
        &'a mut self,
        schema: &'a InputSpec,
        input_mode: &'a ConversionMode,
        output_mode: &'a ResultConversionMode,
        input_format: &'a ConversionFormat,
        output_format: &'a ResultConversionFormat,
        writer: &'a mut W,
    ) -> ShowSchemaConversionBuilder<'a, W> {
        ShowSchemaConversionBuilder::new(
            self,
            schema,
            input_mode,
            output_mode,
            input_format,
            output_format,
            writer,
        )
    }

    // ========================================================================
    // DctapOperations methods
    // ========================================================================

    /// Returns a `LoadDctapBuilder` to load a DCTAP model from `dctap`.
    ///
    /// # Parameters
    /// - `dctap`: input specification for the DCTAP model to load.
    #[cfg(feature = "dctap")]
    pub fn load_dctap<'a>(&'a mut self, dctap: &'a InputSpec) -> LoadDctapBuilder<'a> {
        LoadDctapBuilder::new(self, dctap)
    }

    /// Returns a `SerializeDctapBuilder` that writes the loaded DCTAP
    /// model to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized DCTAP model.
    #[cfg(feature = "dctap")]
    pub fn serialize_dctap<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeDctapBuilder<'a, W> {
        SerializeDctapBuilder::new(self, writer)
    }

    /// Returns a `ResetDctapBuilder` to clear loaded DCTAP from state.
    #[cfg(feature = "dctap")]
    pub fn reset_dctap<'a>(&'a mut self) -> ResetDctapBuilder<'a> {
        ResetDctapBuilder::new(self)
    }

    // ========================================================================
    // RdfConfigOperations methods
    // ========================================================================

    /// Returns a `LoadRdfConfigBuilder` to load RDF configuration from
    /// `rdf_config` (`InputSpec`).
    #[cfg(feature = "rdf-config")]
    pub fn load_rdf_config<'a>(&'a mut self, rdf_config: &'a InputSpec) -> LoadRdfConfigBuilder<'a> {
        LoadRdfConfigBuilder::new(self, rdf_config)
    }

    /// Returns a `SerializeRdfConfigBuilder` that writes the loaded RDF
    /// configuration to `writer`.
    #[cfg(feature = "rdf-config")]
    pub fn serialize_rdf_config<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializeRdfConfigBuilder<'a, W> {
        SerializeRdfConfigBuilder::new(self, writer)
    }

    /// Returns a `ResetRdfConfigBuilder` to clear the loaded RDF
    /// configuration.
    #[cfg(feature = "rdf-config")]
    pub fn reset_rdf_config<'a>(&'a mut self) -> ResetRdfConfigBuilder<'a> {
        ResetRdfConfigBuilder::new(self)
    }

    // ========================================================================
    // PgSchemaOperations methods
    // ========================================================================

    /// Returns a `LoadPgSchemaBuilder` to load a PGSchema from `pg_schema`.
    ///
    /// # Parameters
    /// - `pg_schema`: input specification for the PGSchema to load.
    #[cfg(feature = "pgschema")]
    pub fn load_pg_schema<'a>(&'a mut self, pg_schema: &'a InputSpec) -> LoadPgSchemaBuilder<'a> {
        LoadPgSchemaBuilder::new(self, pg_schema)
    }

    /// Returns a `SerializePgSchemaBuilder` that writes the loaded
    /// PGSchema to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized PGSchema.
    #[cfg(feature = "pgschema")]
    pub fn serialize_pg_schema<'a, W: io::Write>(&'a self, writer: &'a mut W) -> SerializePgSchemaBuilder<'a, W> {
        SerializePgSchemaBuilder::new(self, writer)
    }

    /// Returns a `ResetPgSchemaBuilder` to clear the loaded PGSchema.
    #[cfg(feature = "pgschema")]
    pub fn reset_pg_schema<'a>(&'a mut self) -> ResetPgSchemaBuilder<'a> {
        ResetPgSchemaBuilder::new(self)
    }

    /// Returns a `LoadTypemapBuilder` to load a typemap into state.
    ///
    /// # Parameters
    /// - `typemap`: input specification for the typemap to load.
    #[cfg(feature = "pgschema")]
    pub fn load_typemap<'a>(&'a mut self, typemap: &'a InputSpec) -> LoadTypemapBuilder<'a> {
        LoadTypemapBuilder::new(self, typemap)
    }

    /// Returns a `ResetTypemapBuilder` to clear the typemap.
    #[cfg(feature = "pgschema")]
    pub fn reset_typemap<'a>(&'a mut self) -> ResetTypemapBuilder<'a> {
        ResetTypemapBuilder::new(self)
    }

    /// Returns a `PgSchemaValidationBuilder` to validate the currently
    /// loaded PGSchema and typemap.
    #[cfg(feature = "pgschema")]
    pub fn validate_pgschema<'a>(&'a mut self) -> PgSchemaValidationBuilder<'a> {
        PgSchemaValidationBuilder::new(self)
    }

    /// Returns a `SerializePgSchemaValidationResultsBuilder` to write PG
    /// schema validation results to `writer`.
    ///
    /// # Parameters
    /// - `writer`: output target for the serialized PGSchema validation results.
    #[cfg(feature = "pgschema")]
    pub fn serialize_pgschema_validation_results<'a, W: io::Write>(
        &'a self,
        writer: &'a mut W,
    ) -> SerializePgSchemaValidationResultsBuilder<'a, W> {
        SerializePgSchemaValidationResultsBuilder::new(self, writer)
    }

    /// Returns a `ResetPgSchemaValidationBuilder` to clear PGSchema
    /// validation results.
    #[cfg(feature = "pgschema")]
    pub fn reset_pg_schema_validation<'a>(&'a mut self) -> ResetPgSchemaValidationBuilder<'a> {
        ResetPgSchemaValidationBuilder::new(self)
    }

    // ========================================================================
    // PgDbOperations methods
    // ========================================================================

    /// Returns a `ConnectPgDbBuilder` to open (creating if necessary) a
    /// property graph database and store its connection info for later
    /// `load_pg_db`/`query_cypher` calls.
    ///
    /// # Parameters
    /// - `path`: path to the database directory (not needed with `.with_in_memory(true)`).
    #[cfg(all(feature = "pg-db", not(target_family = "wasm")))]
    pub fn connect_pg_db<'a>(&'a mut self, path: Option<&'a Path>) -> ConnectPgDbBuilder<'a> {
        ConnectPgDbBuilder::new(self, path)
    }

    /// Returns a `PgDbDdlBuilder` to derive a property graph schema from
    /// `data` and emit it as DDL. Never touches loaded RDF data or the
    /// database connection.
    ///
    /// # Parameters
    /// - `data`: RDF data to derive the schema from.
    #[cfg(all(feature = "pg-db", not(target_family = "wasm")))]
    pub fn pg_db_ddl<'a>(&'a self, data: &'a [InputSpec]) -> PgDbDdlBuilder<'a> {
        PgDbDdlBuilder::new(self, data)
    }

    /// Returns a `LoadPgDbBuilder` to load `data`, validate it with SHACL,
    /// derive a property graph schema, and copy it into the connected
    /// database.
    ///
    /// # Parameters
    /// - `data`: RDF data to load.
    /// - `writer`: destination for progress output.
    #[cfg(all(feature = "pg-db", not(target_family = "wasm")))]
    pub fn load_pg_db<'a, W: io::Write>(
        &'a mut self,
        data: &'a [InputSpec],
        writer: &'a mut W,
    ) -> LoadPgDbBuilder<'a, W> {
        LoadPgDbBuilder::new(self, data, writer)
    }

    /// Returns a `QueryCypherBuilder` to run a Cypher query against the
    /// connected database.
    ///
    /// # Parameters
    /// - `query`: a file, a URL, `-` for stdin, or the Cypher query text itself.
    #[cfg(all(feature = "pg-db", not(target_family = "wasm")))]
    pub fn query_cypher<'a>(&'a mut self, query: &'a InputSpec) -> QueryCypherBuilder<'a> {
        QueryCypherBuilder::new(self, query)
    }

    /// Returns a `ResetPgDbConnectionBuilder` to clear the stored property
    /// graph database connection info.
    #[cfg(all(feature = "pg-db", not(target_family = "wasm")))]
    pub fn reset_pg_db_connection<'a>(&'a mut self) -> ResetPgDbConnectionBuilder<'a> {
        ResetPgDbConnectionBuilder::new(self)
    }

    /// Returns the property graph database connection info stored by the
    /// most recent `connect_pg_db` call, if any.
    pub fn pg_db_connection(&self) -> Option<&PgDbConnection> {
        self.pg_db_connection.as_ref()
    }

    // ========================================================================
    // GenerationOperations methods
    // ========================================================================

    /// Returns a `GenerateDataBuilder` to synthesize mock data based on the provided schema.
    ///
    /// # Parameters
    /// - `schema`: input specification for the schema (e.g., ShEx file)
    /// - `schema_format`: format of the provided schema
    /// - `number_entities`: approximate number of target entities to generate. `None` defers to
    ///   the `entity_count` set by [`GenerateDataBuilder::with_config_file`], or the generator's
    ///   own default if neither is given.
    #[cfg(not(target_family = "wasm"))]
    pub fn generate_data<'a>(
        &'a self,
        schema: &'a InputSpec,
        schema_format: &'a GenerationSchemaFormat,
        number_entities: Option<usize>,
    ) -> GenerateDataBuilder<'a> {
        GenerateDataBuilder::new(self, schema, schema_format, number_entities)
    }

    // ========================================================================
    // PrefixesOperations methods
    // ========================================================================

    /// Returns a `PrefixesBuilder` that exposes the current default `PrefixMap`.
    pub fn prefixes<'a>(&'a self) -> PrefixesBuilder<'a> {
        PrefixesBuilder::new(self)
    }

    /// Returns an `AddPrefixBuilder` to add `alias` associated with `iri` to
    /// the default prefixes.
    pub fn add_prefix<'a>(&'a mut self, alias: &'a str, iri: &'a str) -> AddPrefixBuilder<'a> {
        AddPrefixBuilder::new(self, alias, iri)
    }

    /// Returns a `RemovePrefixBuilder` to remove `alias` from the default prefixes.
    pub fn remove_prefix<'a>(&'a mut self, alias: &'a str) -> RemovePrefixBuilder<'a> {
        RemovePrefixBuilder::new(self, alias)
    }

    /// Returns a `RenamePrefixBuilder` to rename `old_alias` to `new_alias`
    /// in the default prefixes, keeping the same associated IRI.
    pub fn rename_prefix<'a>(&'a mut self, old_alias: &'a str, new_alias: &'a str) -> RenamePrefixBuilder<'a> {
        RenamePrefixBuilder::new(self, old_alias, new_alias)
    }

    /// Returns a `CopyPrefixBuilder` to add `new_alias` to the default
    /// prefixes, associated with the same IRI as `old_alias`.
    pub fn copy_prefix<'a>(&'a mut self, old_alias: &'a str, new_alias: &'a str) -> CopyPrefixBuilder<'a> {
        CopyPrefixBuilder::new(self, old_alias, new_alias)
    }
}

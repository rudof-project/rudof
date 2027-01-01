//! JavaScript API, generated with `wasm-bindgen`. It follows the Python bindings
//! with JavaScript naming: `Rudof.read_shex` becomes `Rudof.readShex`, etc.
//!
//! Optional arguments can be omitted or passed as `undefined`/`null`. Reports
//! are returned as plain objects (see the TypeScript declarations below), and
//! errors are thrown as `Error`s whose `name` is the error category, e.g.
//! `ShExError` or `DataError`.

use crate::{Error, Session, default_config};
use rudof_lib::RudofConfig;
use serde::Serialize;
use std::str::FromStr;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &'static str = r#"
/** The result of ShEx validation: one entry per node/shape association. */
export interface ShExValidationReport {
  /** `true` if every entry is conformant (vacuously, if there are none). */
  conforms: boolean;
  entries: ShExValidationEntry[];
  /** The entries that are not conformant. */
  violations: ShExValidationEntry[];
  /** How many triples the validation read, duplicates included (with `readTriples`). */
  triplesRead?: number;
  /** How many distinct triples the validation read (with `readTriples`). */
  distinctTriplesRead?: number;
  /** The distinct triples the validation read, serialized (with `readTriples`). */
  readTriples?: string;
  /** How many triples are in the valid subgraph (with `subgraphs`). */
  validTriples?: number;
  /** How many triples are in the invalid subgraph (with `subgraphs`). */
  invalidTriples?: number;
  /** The valid subgraph, serialized: the triples matched by the conformant node/shape pairs (with `subgraphs`). */
  validSubgraph?: string;
  /** The invalid subgraph, serialized: the triples read that are not valid (with `subgraphs`). */
  invalidSubgraph?: string;
}

export interface ShExValidationEntry {
  node: string;
  shape: string;
  status: "conformant" | "nonconformant" | "pending" | "inconsistent";
  /** The reason or appinfo carried by the status, if any. */
  details: string | null;
}

/** The result of SHACL validation. */
export interface ShaclValidationReport {
  conforms: boolean;
  entries: ShaclValidationEntry[];
  /** Alias of `entries`. */
  violations: ShaclValidationEntry[];
  /** How many triples the validation read, duplicates included (with `readTriples`). */
  triplesRead?: number;
  /** How many distinct triples the validation read (with `readTriples`). */
  distinctTriplesRead?: number;
  /** The distinct triples the validation read, serialized (with `readTriples`). */
  readTriples?: string;
  /** How many triples are in the valid subgraph (with `subgraphs`). */
  validTriples?: number;
  /** How many triples are in the invalid subgraph (with `subgraphs`). */
  invalidTriples?: number;
  /** The valid subgraph, serialized: the triples read for the conformant focus node/shape pairs (with `subgraphs`). */
  validSubgraph?: string;
  /** The invalid subgraph, serialized: the triples read that are not valid (with `subgraphs`). */
  invalidSubgraph?: string;
}

export interface ShaclValidationEntry {
  focusNode: string;
  path: string | null;
  value: string | null;
  sourceShape: string | null;
  constraintComponent: string;
  /** `Violation`, `Warning`, `Info`, ... or the IRI of a custom severity. */
  severity: string;
  messages: { text: string; lang: string | null }[];
}

/** The result of a SPARQL query. */
export type QueryResults =
  | { kind: "select"; variables: string[]; rows: (string | null)[][] }
  | { kind: "ask"; boolean: boolean }
  | { kind: "graph"; graph: string };

/** The result of property graph schema validation. */
export interface PgSchemaValidationReport {
  conforms: boolean;
  entries: PgSchemaValidationEntry[];
  /** The entries that do not conform. */
  violations: PgSchemaValidationEntry[];
}

export interface PgSchemaValidationEntry {
  nodeId: string;
  typeName: string;
  conforms: boolean;
  /** The errors or evidences, joined by `; `. */
  details: string;
}

/** The differences between two RDF graphs. Triples are in N-Triples, without the final `.`. */
export interface GraphDiff {
  relation: "isomorphic" | "equivalent" | "subgraph" | "supergraph" | "different";
  mode: "injective" | "homomorphic" | "entailment";
  /** `true` if the blank node mapping is proven to be the best one. */
  exact: boolean;
  onlyInFirst: string[];
  onlyInSecond: string[];
  /** `[blank node, term]` pairs from the first graph to the second one. */
  firstToSecond: [string, string][];
  /** `[blank node, term]` pairs from the second graph to the first one. */
  secondToFirst: [string, string][];
  /** A report for people, with the triples written with the prefixes of the documents. */
  report: string;
}

/** The arcs around a node. */
export interface NodeNeighborhood {
  arcs: NeighborArc[];
  /** `true` if there were more arcs than the requested limit. */
  truncated: boolean;
}

export interface NeighborArc {
  root: string;
  direction: "outgoing" | "incoming";
  depth: number;
  node: string;
  predicate: string;
  neighbor: string;
  isLast: boolean;
}

/** The triples matching a pattern. */
export interface Triples {
  triples: Triple[];
  /** `true` if more triples matched than the requested limit. */
  truncated: boolean;
}

/**
 * A triple of the loaded RDF data. Its three terms are written in the syntax
 * `addTriple` and `removeTriple` read (an IRI in angle brackets, a literal with the
 * lexical form it was written with) so a triple read from the graph goes back into
 * them unedited.
 */
export interface Triple {
  /** An IRI or a blank node. */
  subject: string;
  predicate: string;
  /** An IRI, a blank node, a literal or a triple term. */
  object: string;
}

/** The result of `checkShex`. */
export interface ShExCheck {
  valid: boolean;
  message: string;
}

/** An element of a ShEx schema selected by `evaluateShexPath`. */
export interface ShExPathMatch {
  /** Where the element is in the ShExJ form of the schema, as a JSON Pointer. */
  location: string;
  /** The element, as ShExJ: an object, an array or an atomic value. */
  value: unknown;
}

/** Data generated from a schema by `generate`. */
export interface GeneratedData {
  /** The graph as RDF (Turtle); from a PG-Schema, the RDF encoding of the property graph. */
  data: string;
  /** A ShapeMap (compact syntax) with the shape of every generated node. */
  shapemap: string;
  /** From a PG-Schema: the graph in rudof's property graph format. */
  propertyGraph: string | null;
  /** From a PG-Schema: the type of every node and edge. */
  typeMap: string | null;
  /** With `[violations]`: what a validator of the schema's language must report (JSON Lines). */
  labels: string | null;
  /** With `[violations]` and a PG-Schema: the same for the graph read as RDF. */
  rdfLabels: string | null;
}

/** A kind of external shape resolver, for `addExternalResolver`. */
export interface ExternalResolver {
  name: string;
  description: string;
  specSyntax: string;
}
"#;

#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
    // ShEx `IMPORT`s (and other dereferenced IRIs) are fetched with `fetch`,
    // from the asynchronous methods (e.g. `readShexAsync`).
    #[cfg(feature = "endpoints")]
    rudof_rdf::jspi::enable_dereferencing();
}

impl From<Error> for JsValue {
    fn from(error: Error) -> Self {
        let js_error = js_sys::Error::new(error.message());
        js_error.set_name(error.name());
        js_error.into()
    }
}

/// Reads a batch of triples passed as an array of `[subject, predicate, object]`
/// arrays.
fn from_js_triples(triples: JsValue) -> Result<Vec<(String, String, String)>, JsValue> {
    serde_wasm_bindgen::from_value(triples).map_err(|e| {
        Error::new(
            "DataError",
            format!("Expected an array of [subject, predicate, object] triples: {e}"),
        )
        .into()
    })
}

/// Converts a report to a plain object (`null` for missing values, arrays for
/// lists and tuples).
pub(crate) fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| Error::new("RudofError", e.to_string()).into())
}

/// Configuration of a `Rudof` instance.
#[wasm_bindgen(js_name = RudofConfig)]
pub struct JsRudofConfig {
    inner: RudofConfig,
}

#[wasm_bindgen(js_class = RudofConfig)]
impl JsRudofConfig {
    /// The default configuration. As there is no current directory to derive a
    /// base IRI from, relative IRIs are resolved against rudof's default base
    /// (`http://base`, see `auto_base`) unless a base is given.
    #[wasm_bindgen(constructor)]
    pub fn new() -> JsRudofConfig {
        JsRudofConfig {
            inner: default_config(),
        }
    }

    /// Parses a configuration in TOML, with the same keys as `rudof.toml`,
    /// e.g. `base_iri = "http://example.org/"`.
    #[wasm_bindgen(js_name = fromToml)]
    pub fn from_toml(toml: &str) -> Result<JsRudofConfig, JsValue> {
        let inner = RudofConfig::from_str(toml).map_err(Error::from)?;
        Ok(JsRudofConfig { inner })
    }
}

impl Default for JsRudofConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// A rudof session: loaded data, schemas and results persist across calls
/// until a `reset*` method clears them.
#[wasm_bindgen(js_name = Rudof)]
pub struct JsRudof {
    pub(crate) session: Session,
}

#[wasm_bindgen(js_class = Rudof)]
impl JsRudof {
    /// Creates a session with `config`, or with the default configuration.
    #[wasm_bindgen(constructor)]
    pub fn new(config: Option<JsRudofConfig>) -> JsRudof {
        JsRudof {
            session: Session::new(config.map(|c| c.inner)),
        }
    }

    /// Replaces the configuration used by future operations.
    #[wasm_bindgen(js_name = updateConfig)]
    pub fn update_config(&mut self, config: &JsRudofConfig) {
        self.session.update_config(config.inner.clone());
    }

    /// The version of the underlying rudof library.
    #[wasm_bindgen(js_name = getVersion)]
    pub fn get_version(&self) -> String {
        self.session.version()
    }

    // RDF data

    /// Loads RDF data from a string. `format` defaults to `turtle`; with
    /// `merge`, the data is added to the current data instead of replacing it.
    #[wasm_bindgen(js_name = readData)]
    pub fn read_data(
        &mut self,
        data: &str,
        format: Option<String>,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        merge: Option<bool>,
    ) -> Result<(), JsValue> {
        Ok(self
            .session
            .read_data(data, format.as_deref(), base.as_deref(), reader_mode.as_deref(), merge)?)
    }

    /// Compares two RDF graphs, given as strings, up to blank node renaming
    /// (RDF 1.2 triple terms included). Formats default to `turtle`. The
    /// loaded data is neither used nor modified.
    ///
    /// `mode` says how blank nodes may be mapped when checking containment:
    /// `"injective"` (default), `"homomorphic"` or `"entailment"`.
    ///
    /// Returns `"isomorphic"`, `"equivalent"` (each contained in the other,
    /// not isomorphic), `"subgraph"` (the first contained in the second),
    /// `"supergraph"` or `"different"`.
    #[wasm_bindgen(js_name = compareData)]
    #[allow(clippy::too_many_arguments)]
    pub fn compare_data(
        &self,
        data1: &str,
        data2: &str,
        format1: Option<String>,
        format2: Option<String>,
        base1: Option<String>,
        base2: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        mode: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self.session.compare_data(
            data1,
            data2,
            format1.as_deref(),
            format2.as_deref(),
            base1.as_deref(),
            base2.as_deref(),
            reader_mode.as_deref(),
            mode.as_deref(),
        )?)
    }

    /// Compares the loaded RDF data (the first graph) with `other`, given as a
    /// string; see `compareData`. The loaded data is not modified.
    #[wasm_bindgen(js_name = compareLoadedData)]
    pub fn compare_loaded_data(
        &self,
        other: &str,
        format: Option<String>,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        mode: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self.session.compare_loaded_data(
            other,
            format.as_deref(),
            base.as_deref(),
            reader_mode.as_deref(),
            mode.as_deref(),
        )?)
    }

    /// Compares two RDF graphs like `compareData`, and also returns the triples
    /// of each graph that the other one does not have: an object with
    /// `relation`, `mode`, `exact`, `onlyInFirst`, `onlyInSecond` (triples in
    /// N-Triples), `firstToSecond` and `secondToFirst` (`[blank node, term]` pairs).
    #[wasm_bindgen(js_name = diffData, unchecked_return_type = "GraphDiff")]
    #[allow(clippy::too_many_arguments)]
    pub fn diff_data(
        &self,
        data1: &str,
        data2: &str,
        format1: Option<String>,
        format2: Option<String>,
        base1: Option<String>,
        base2: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        mode: Option<String>,
        #[wasm_bindgen(js_name = "exactSearchLimit")] exact_search_limit: Option<usize>,
    ) -> Result<JsValue, JsValue> {
        let diff = self.session.diff_data(
            data1,
            data2,
            format1.as_deref(),
            format2.as_deref(),
            base1.as_deref(),
            base2.as_deref(),
            reader_mode.as_deref(),
            mode.as_deref(),
            exact_search_limit,
        )?;
        to_js(&diff)
    }

    /// Like `diffData`, with the loaded RDF data as the first graph.
    #[wasm_bindgen(js_name = diffLoadedData, unchecked_return_type = "GraphDiff")]
    pub fn diff_loaded_data(
        &self,
        other: &str,
        format: Option<String>,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        mode: Option<String>,
        #[wasm_bindgen(js_name = "exactSearchLimit")] exact_search_limit: Option<usize>,
    ) -> Result<JsValue, JsValue> {
        let diff = self.session.diff_loaded_data(
            other,
            format.as_deref(),
            base.as_deref(),
            reader_mode.as_deref(),
            mode.as_deref(),
            exact_search_limit,
        )?;
        to_js(&diff)
    }

    /// Serializes the current RDF data, by default in `compact` format. With the `html`
    /// format, `vizEngine` selects the library that draws the interactive page: `d3` (the
    /// default), `cytoscape` or `jointjs`. In the diagrams of RDF graphs, `predicateNodes`
    /// selects the predicates that are nodes: `none`, `all` or `described` (only the
    /// predicates that are also a subject or an object). Without it, the configuration
    /// decides, and its default is `none`.
    #[wasm_bindgen(js_name = serializeData)]
    pub fn serialize_data(
        &mut self,
        format: Option<String>,
        #[wasm_bindgen(js_name = "vizEngine")] viz_engine: Option<String>,
        #[wasm_bindgen(js_name = "predicateNodes")] predicate_nodes: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self
            .session
            .serialize_data(format.as_deref(), viz_engine.as_deref(), predicate_nodes.as_deref())?)
    }

    // ShEx

    /// Loads a ShEx schema from a string (`shexc` by default).
    #[wasm_bindgen(js_name = readShex)]
    pub fn read_shex(
        &mut self,
        schema: &str,
        format: Option<String>,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
    ) -> Result<(), JsValue> {
        Ok(self
            .session
            .read_shex(schema, format.as_deref(), base.as_deref(), reader_mode.as_deref())?)
    }

    /// Serializes the current ShEx schema, or only the shape `shapeLabel`. With the `html`
    /// format, `vizEngine` selects the library that draws the interactive UML page: `d3`
    /// (the default), `cytoscape` or `jointjs`.
    #[wasm_bindgen(js_name = serializeCurrentShex)]
    pub fn serialize_current_shex(
        &self,
        format: Option<String>,
        #[wasm_bindgen(js_name = "shapeLabel")] shape_label: Option<String>,
        #[wasm_bindgen(js_name = "vizEngine")] viz_engine: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self
            .session
            .serialize_current_shex(format.as_deref(), shape_label.as_deref(), viz_engine.as_deref())?)
    }

    /// Loads a ShapeMap from a string, e.g. `:alice@:Person` or
    /// `{FOCUS :name _}@:Person`.
    #[wasm_bindgen(js_name = readShapemap)]
    pub fn read_shapemap(
        &mut self,
        shapemap: &str,
        format: Option<String>,
        #[wasm_bindgen(js_name = "baseNodes")] base_nodes: Option<String>,
        #[wasm_bindgen(js_name = "baseShapes")] base_shapes: Option<String>,
    ) -> Result<(), JsValue> {
        Ok(self.session.read_shapemap(
            shapemap,
            format.as_deref(),
            base_nodes.as_deref(),
            base_shapes.as_deref(),
        )?)
    }

    /// Serializes the current ShapeMap.
    #[wasm_bindgen(js_name = serializeShapemap)]
    pub fn serialize_shapemap(&self, format: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.serialize_shapemap(format.as_deref())?)
    }

    /// Validates the current data against the ShEx schema, for the
    /// associations in the current ShapeMap. With `readTriples`, the report
    /// also carries `triplesRead`, `distinctTriplesRead` and `readTriples`.
    /// With `subgraphs`, it also carries `validTriples` and `validSubgraph`,
    /// the triples matched by the conformant node/shape pairs, and
    /// `invalidTriples` and `invalidSubgraph`, the triples read that are not
    /// valid. The triples are serialized in `readTriplesFormat` (default
    /// `turtle`).
    #[wasm_bindgen(js_name = validateShex, unchecked_return_type = "ShExValidationReport")]
    pub fn validate_shex(
        &mut self,
        #[wasm_bindgen(js_name = "readTriples")] read_triples: Option<bool>,
        #[wasm_bindgen(js_name = "readTriplesFormat")] read_triples_format: Option<String>,
        subgraphs: Option<bool>,
    ) -> Result<JsValue, JsValue> {
        to_js(&self.session.validate_shex(
            read_triples.unwrap_or(false),
            read_triples_format.as_deref(),
            subgraphs.unwrap_or(false),
        )?)
    }

    /// Serializes the results of the most recent ShEx validation.
    #[wasm_bindgen(js_name = serializeShexValidationResults)]
    pub fn serialize_shex_validation_results(
        &self,
        format: Option<String>,
        #[wasm_bindgen(js_name = "sortMode")] sort_mode: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self
            .session
            .serialize_shex_validation_results(format.as_deref(), sort_mode.as_deref())?)
    }

    // SHACL

    /// Loads a SHACL shapes graph from a string (`turtle` by default). Without
    /// `shapes`, the shapes are taken from the current data.
    #[wasm_bindgen(js_name = readShacl)]
    pub fn read_shacl(
        &mut self,
        shapes: Option<String>,
        format: Option<String>,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
    ) -> Result<(), JsValue> {
        Ok(self.session.read_shacl(
            shapes.as_deref(),
            format.as_deref(),
            base.as_deref(),
            reader_mode.as_deref(),
        )?)
    }

    /// Serializes the current SHACL shapes graph. The `plantuml`, `svg`, `png` and `html`
    /// formats draw it. With the `html` format, `vizEngine` selects the library that draws the
    /// page: `d3` (the default), `cytoscape` or `jointjs`.
    #[wasm_bindgen(js_name = serializeShacl)]
    pub fn serialize_shacl(
        &self,
        format: Option<String>,
        #[wasm_bindgen(js_name = "vizEngine")] viz_engine: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self.session.serialize_shacl(format.as_deref(), viz_engine.as_deref())?)
    }

    /// Validates the current data against the SHACL shapes graph, with the
    /// `native` (default) or `sparql` engine. `fetchStrategy` (`on-demand`,
    /// the default, or `by-shape`) selects how the data of a SPARQL endpoint
    /// is fetched; see `validateShaclAsync`. With `readTriples` (native
    /// engine only), the report also carries `triplesRead`,
    /// `distinctTriplesRead` and `readTriples`. With `subgraphs` (native
    /// engine only), it also carries `validTriples` and `validSubgraph`, the
    /// triples read while validating the conformant focus node/shape pairs,
    /// and `invalidTriples` and `invalidSubgraph`, the triples read that are
    /// not valid. The triples are serialized in `readTriplesFormat` (default
    /// `turtle`).
    #[wasm_bindgen(js_name = validateShacl, unchecked_return_type = "ShaclValidationReport")]
    pub fn validate_shacl(
        &mut self,
        mode: Option<String>,
        #[wasm_bindgen(js_name = "fetchStrategy")] fetch_strategy: Option<String>,
        #[wasm_bindgen(js_name = "readTriples")] read_triples: Option<bool>,
        #[wasm_bindgen(js_name = "readTriplesFormat")] read_triples_format: Option<String>,
        subgraphs: Option<bool>,
    ) -> Result<JsValue, JsValue> {
        to_js(&self.session.validate_shacl(
            mode.as_deref(),
            fetch_strategy.as_deref(),
            read_triples.unwrap_or(false),
            read_triples_format.as_deref(),
            subgraphs.unwrap_or(false),
        )?)
    }

    /// Serializes the results of the most recent SHACL validation.
    #[wasm_bindgen(js_name = serializeShaclValidationResults)]
    pub fn serialize_shacl_validation_results(
        &self,
        format: Option<String>,
        #[wasm_bindgen(js_name = "sortMode")] sort_mode: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self
            .session
            .serialize_shacl_validation_results(format.as_deref(), sort_mode.as_deref())?)
    }

    // SPARQL

    /// Loads a SPARQL query. Its type is detected when `queryType` is omitted.
    #[wasm_bindgen(js_name = readQuery)]
    pub fn read_query(
        &mut self,
        query: &str,
        #[wasm_bindgen(js_name = "queryType")] query_type: Option<String>,
    ) -> Result<(), JsValue> {
        Ok(self.session.read_query(query, query_type.as_deref())?)
    }

    /// Runs the current query against the current data.
    #[wasm_bindgen(js_name = runQuery, unchecked_return_type = "QueryResults")]
    pub fn run_query(&mut self) -> Result<JsValue, JsValue> {
        to_js(&self.session.run_query()?)
    }

    /// Serializes the results of the most recent query.
    #[wasm_bindgen(js_name = serializeQueryResults)]
    pub fn serialize_query_results(&self, format: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.serialize_query_results(format.as_deref())?)
    }

    // Prefixes

    /// The default prefixes, as `[alias, iri]` pairs.
    #[wasm_bindgen(unchecked_return_type = "[string, string][]")]
    pub fn prefixes(&self) -> Result<JsValue, JsValue> {
        to_js(&self.session.prefixes())
    }

    #[wasm_bindgen(js_name = addPrefix)]
    pub fn add_prefix(&mut self, alias: &str, iri: &str) -> Result<(), JsValue> {
        Ok(self.session.add_prefix(alias, iri)?)
    }

    #[wasm_bindgen(js_name = removePrefix)]
    pub fn remove_prefix(&mut self, alias: &str) -> Result<(), JsValue> {
        Ok(self.session.remove_prefix(alias)?)
    }

    #[wasm_bindgen(js_name = renamePrefix)]
    pub fn rename_prefix(
        &mut self,
        #[wasm_bindgen(js_name = "oldAlias")] old_alias: &str,
        #[wasm_bindgen(js_name = "newAlias")] new_alias: &str,
    ) -> Result<(), JsValue> {
        Ok(self.session.rename_prefix(old_alias, new_alias)?)
    }

    #[wasm_bindgen(js_name = copyPrefix)]
    pub fn copy_prefix(
        &mut self,
        #[wasm_bindgen(js_name = "oldAlias")] old_alias: &str,
        #[wasm_bindgen(js_name = "newAlias")] new_alias: &str,
    ) -> Result<(), JsValue> {
        Ok(self.session.copy_prefix(old_alias, new_alias)?)
    }

    // Resets

    /// Clears all the state: data, schemas, queries and results.
    #[wasm_bindgen(js_name = resetAll)]
    pub fn reset_all(&mut self) {
        self.session.reset_all();
    }

    #[wasm_bindgen(js_name = resetData)]
    pub fn reset_data(&mut self) {
        self.session.reset_data();
    }

    /// Unloads the ShEx schema, ShapeMap and ShEx validation results.
    #[wasm_bindgen(js_name = resetShex)]
    pub fn reset_shex(&mut self) {
        self.session.reset_shex();
    }

    /// Unloads only the ShEx schema.
    #[wasm_bindgen(js_name = resetShexSchema)]
    pub fn reset_shex_schema(&mut self) {
        self.session.reset_shex_schema();
    }

    #[wasm_bindgen(js_name = resetShapemap)]
    pub fn reset_shapemap(&mut self) {
        self.session.reset_shapemap();
    }

    /// Unloads only the SHACL shapes graph.
    #[wasm_bindgen(js_name = resetShacl)]
    pub fn reset_shacl(&mut self) {
        self.session.reset_shacl();
    }

    /// Unloads the SHACL shapes graph and SHACL validation results.
    #[wasm_bindgen(js_name = resetShaclValidation)]
    pub fn reset_shacl_validation(&mut self) {
        self.session.reset_shacl_validation();
    }

    #[wasm_bindgen(js_name = resetQuery)]
    pub fn reset_query(&mut self) {
        self.session.reset_query();
    }

    #[wasm_bindgen(js_name = resetQueryResults)]
    pub fn reset_query_results(&mut self) {
        self.session.reset_query_results();
    }

    #[cfg(feature = "dctap")]
    #[wasm_bindgen(js_name = resetDctap)]
    pub fn reset_dctap(&mut self) {
        self.session.reset_dctap();
    }

    #[cfg(feature = "rdf-config")]
    #[wasm_bindgen(js_name = resetRdfConfig)]
    pub fn reset_rdf_config(&mut self) {
        self.session.reset_rdf_config();
    }

    #[wasm_bindgen(js_name = resetServiceDescription)]
    pub fn reset_service_description(&mut self) {
        self.session.reset_service_description();
    }

    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = resetPgschema)]
    pub fn reset_pgschema(&mut self) {
        self.session.reset_pgschema();
    }

    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = resetTypemap)]
    pub fn reset_typemap(&mut self) {
        self.session.reset_typemap();
    }

    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = resetPgschemaValidation)]
    pub fn reset_pgschema_validation(&mut self) {
        self.session.reset_pgschema_validation();
    }

    /// Clears the ShEx, SHACL and property graph schema validation state: the
    /// results, and the schemas and ShapeMap they were computed with.
    #[wasm_bindgen(js_name = resetValidationResults)]
    pub fn reset_validation_results(&mut self) {
        self.session.reset_validation_results();
    }

    // More RDF data operations

    /// Dereferences an IRI and adds the retrieved triples to the current data.
    /// HTTP requests are not available on wasm, where it throws a `DataError`.
    pub fn dereference(
        &mut self,
        uri: &str,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        merge: Option<bool>,
    ) -> Result<(), JsValue> {
        Ok(self.session.dereference(uri, reader_mode.as_deref(), merge)?)
    }

    /// The known SPARQL endpoints, as `[name, url]` pairs. Always empty in
    /// builds without the `endpoints` feature.
    #[wasm_bindgen(js_name = listEndpoints, unchecked_return_type = "[string, string][]")]
    pub fn list_endpoints(&mut self) -> Result<JsValue, JsValue> {
        to_js(&self.session.list_endpoints()?)
    }

    /// Describes the nodes selected by `nodeSelector` (a term, e.g. `:alice` or
    /// `<<( :alice :name "Alice" )>>`, or a selector such as `{FOCUS :knows _}`), with
    /// their outgoing and/or incoming arcs (`mode`: `outgoing`, `incoming` or
    /// `both`).
    #[wasm_bindgen(js_name = nodeInfo)]
    pub fn node_info(
        &mut self,
        #[wasm_bindgen(js_name = "nodeSelector")] node_selector: &str,
        predicates: Option<Vec<String>>,
        mode: Option<String>,
        #[wasm_bindgen(js_name = "showColors")] show_colors: Option<bool>,
        depth: Option<usize>,
    ) -> Result<String, JsValue> {
        Ok(self.session.node_info(
            node_selector,
            predicates.as_deref(),
            mode.as_deref(),
            show_colors,
            depth,
        )?)
    }

    /// The arcs around the nodes selected by `nodeSelector`, up to `depth`
    /// hops away. With `limit`, at most that many arcs are returned.
    #[wasm_bindgen(js_name = nodeNeighborhood, unchecked_return_type = "NodeNeighborhood")]
    pub fn node_neighborhood(
        &self,
        #[wasm_bindgen(js_name = "nodeSelector")] node_selector: &str,
        predicates: Option<Vec<String>>,
        mode: Option<String>,
        depth: Option<usize>,
        #[wasm_bindgen(js_name = "strictIris")] strict_iris: Option<bool>,
        limit: Option<usize>,
    ) -> Result<JsValue, JsValue> {
        to_js(&self.session.node_neighborhood(
            node_selector,
            predicates.as_deref(),
            mode.as_deref(),
            depth,
            strict_iris,
            limit,
        )?)
    }

    /// Adds a triple to the loaded RDF data. The terms are written as text, in RDF 1.2
    /// Turtle syntax: `<http://example.org/alice>`, `ex:alice`, `_:b1`, `"Alice"`,
    /// `"Alice"@en`, `"Shalom"@he--rtl`, `23`, `"23"^^xsd:integer`, and the triple term
    /// `<<( ex:alice ex:name "Alice" )>>`.
    #[wasm_bindgen(js_name = addTriple)]
    pub fn add_triple(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        #[wasm_bindgen(js_name = "strictIris")] strict_iris: Option<bool>,
    ) -> Result<(), JsValue> {
        Ok(self.session.add_triple(subject, predicate, object, strict_iris)?)
    }

    /// Removes a triple from the loaded RDF data, written as in `addTriple`.
    #[wasm_bindgen(js_name = removeTriple)]
    pub fn remove_triple(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        #[wasm_bindgen(js_name = "strictIris")] strict_iris: Option<bool>,
    ) -> Result<(), JsValue> {
        Ok(self.session.remove_triple(subject, predicate, object, strict_iris)?)
    }

    /// Adds several triples to the loaded RDF data in one operation, passed as an
    /// array of `[subject, predicate, object]` arrays whose terms are written as in
    /// `addTriple`. Every triple is parsed before any of them is added, so a batch
    /// holding a term that cannot be parsed changes nothing.
    #[wasm_bindgen(js_name = addTriples)]
    pub fn add_triples(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "[string, string, string][]")] triples: JsValue,
        #[wasm_bindgen(js_name = "strictIris")] strict_iris: Option<bool>,
    ) -> Result<(), JsValue> {
        Ok(self.session.add_triples(&from_js_triples(triples)?, strict_iris)?)
    }

    /// Removes several triples from the loaded RDF data in one operation, passed as
    /// in `addTriples`.
    #[wasm_bindgen(js_name = removeTriples)]
    pub fn remove_triples(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "[string, string, string][]")] triples: JsValue,
        #[wasm_bindgen(js_name = "strictIris")] strict_iris: Option<bool>,
    ) -> Result<(), JsValue> {
        Ok(self.session.remove_triples(&from_js_triples(triples)?, strict_iris)?)
    }

    /// Opens a staging frame over the loaded RDF data, returning the new staging
    /// depth, so the changes made from now on can be kept with `commitStaging` or
    /// discarded with `rollbackStaging`. Frames nest, and the innermost one is the
    /// one a commit or a rollback closes.
    ///
    /// What is staged is the loaded data, and nothing else: a schema loaded inside a
    /// frame stays loaded after a rollback, including one read out of the data graph
    /// itself. What a rollback clears is the state computed from the data it
    /// discards: the validation results, the query results and the loaded query.
    #[wasm_bindgen(js_name = beginStaging)]
    pub fn begin_staging(&mut self) -> Result<usize, JsValue> {
        Ok(self.session.begin_staging()?)
    }

    /// Keeps what the innermost open staging frame staged, closing it. A frame nested
    /// in another hands its changes over to the enclosing frame, so rolling that one
    /// back still undoes them.
    #[wasm_bindgen(js_name = commitStaging)]
    pub fn commit_staging(&mut self) -> Result<(), JsValue> {
        Ok(self.session.commit_staging()?)
    }

    /// Discards what the innermost open staging frame staged, closing it and putting
    /// the loaded data back as it was when the frame was opened.
    #[wasm_bindgen(js_name = rollbackStaging)]
    pub fn rollback_staging(&mut self) -> Result<(), JsValue> {
        Ok(self.session.rollback_staging()?)
    }

    /// How many staging frames are open, zero when nothing is staged.
    #[wasm_bindgen(js_name = stagingDepth)]
    pub fn staging_depth(&self) -> usize {
        self.session.staging_depth()
    }

    /// The triples of the loaded RDF data matching a pattern. Every position left
    /// out (or `undefined`) matches any term, so no pattern at all walks the whole
    /// graph. With `limit`, at most that many triples are returned.
    #[wasm_bindgen(unchecked_return_type = "Triples")]
    pub fn triples(
        &self,
        subject: Option<String>,
        predicate: Option<String>,
        object: Option<String>,
        #[wasm_bindgen(js_name = "strictIris")] strict_iris: Option<bool>,
        limit: Option<usize>,
    ) -> Result<JsValue, JsValue> {
        to_js(&self.session.triples(
            subject.as_deref(),
            predicate.as_deref(),
            object.as_deref(),
            strict_iris,
            limit,
        )?)
    }

    /// Materializes the RDF graph described by the ShEx map extension (`Map`
    /// semantic actions) of the last ShEx validation.
    pub fn materialize(&self, format: Option<String>, node: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.materialize(format.as_deref(), node.as_deref())?)
    }

    // Rules and inference

    /// Loads a SPARQL 1.2 RL rule set from a string (`srl` by default) and compiles it.
    /// It replaces the rule set loaded before.
    #[wasm_bindgen(js_name = readRules)]
    pub fn read_rules(&mut self, rules: &str, format: Option<String>, base: Option<String>) -> Result<(), JsValue> {
        Ok(self.session.read_rules(rules, format.as_deref(), base.as_deref())?)
    }

    /// Applies the loaded rules to the loaded RDF data and returns the inferred triples
    /// in an RDF format (`turtle` by default). `strategy` selects the inference strategy
    /// (`naive`, the default).
    pub fn infer(&self, format: Option<String>, strategy: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.infer(format.as_deref(), strategy.as_deref())?)
    }

    /// Runs the SHACL 1.2 inference rules of the loaded shapes on the loaded RDF data and
    /// returns the inferred triples in an RDF format (`turtle` by default). With
    /// `ruleSets`, only the rules of those rule sets run. A rule set is an IRI or a
    /// prefixed name of the shapes graph.
    #[wasm_bindgen(js_name = inferShacl)]
    pub fn infer_shacl(&self, format: Option<String>, rule_sets: Option<Vec<String>>) -> Result<String, JsValue> {
        Ok(self.session.infer_shacl(format.as_deref(), rule_sets)?)
    }

    /// Forgets the loaded rule set.
    #[wasm_bindgen(js_name = resetRules)]
    pub fn reset_rules(&mut self) {
        self.session.reset_rules();
    }

    // More ShEx operations

    /// Checks whether a ShEx schema is well formed, without loading it.
    #[wasm_bindgen(js_name = checkShex, unchecked_return_type = "ShExCheck")]
    pub fn check_shex(&self, schema: &str, format: Option<String>, base: Option<String>) -> Result<JsValue, JsValue> {
        to_js(&self.session.check_shex(schema, format.as_deref(), base.as_deref())?)
    }

    /// Evaluates a [ShExPath](https://shexspec.github.io/spec/ShExPath) against the loaded ShEx
    /// schema, written with the prefixes and base of the schema. Returns the selected elements in
    /// order, with their duplicates.
    #[wasm_bindgen(js_name = evaluateShexPath, unchecked_return_type = "ShExPathMatch[]")]
    pub fn evaluate_shex_path(&self, path: &str) -> Result<JsValue, JsValue> {
        to_js(&self.session.evaluate_shex_path(path)?)
    }

    /// Adds an external shape resolver, configured by `spec` (see
    /// `Rudof.listExternalResolvers()`).
    #[wasm_bindgen(js_name = addExternalResolver)]
    pub fn add_external_resolver(&mut self, spec: &str) -> Result<(), JsValue> {
        Ok(self.session.add_external_resolver(spec)?)
    }

    #[wasm_bindgen(js_name = clearExternalResolvers)]
    pub fn clear_external_resolvers(&mut self) {
        self.session.clear_external_resolvers();
    }

    /// The kinds of external shape resolvers available.
    #[wasm_bindgen(js_name = listExternalResolvers, unchecked_return_type = "ExternalResolver[]")]
    pub fn list_external_resolvers() -> Result<JsValue, JsValue> {
        to_js(&Session::list_external_resolvers())
    }

    // Schema conversion and comparison

    /// Compares two schemas (`mode1`/`mode2`: `shex`, `shacl`, ...), or only
    /// the shapes `label1` and `label2`.
    #[cfg(feature = "comparison")]
    #[wasm_bindgen(js_name = compareSchemas)]
    #[allow(clippy::too_many_arguments)]
    pub fn compare_schemas(
        &mut self,
        schema1: &str,
        schema2: &str,
        mode1: &str,
        mode2: &str,
        format1: &str,
        format2: &str,
        base1: Option<String>,
        base2: Option<String>,
        label1: Option<String>,
        label2: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self.session.compare_schemas(
            schema1,
            schema2,
            mode1,
            mode2,
            format1,
            format2,
            base1.as_deref(),
            base2.as_deref(),
            label1.as_deref(),
            label2.as_deref(),
            reader_mode.as_deref(),
        )?)
    }

    /// Converts a schema between modes (e.g. `shex` to `uml`, `shacl` to
    /// `dctap`). The mode `coshamo` is the common model of the languages, with
    /// the format `yaml`. The mode `rdf-config` also has the format `yaml`, and
    /// its prefixes are a second YAML document. Conversions that write to a folder (HTML)
    /// or render images are not available on wasm. The `uml` mode with the
    /// `html` format writes an interactive page, drawn with `vizEngine`. The input mode
    /// `uml`, with the format `plantuml`, reads a diagram that rudof wrote. The
    /// `shapemap` mode converts the targets of SHACL shapes to a ShapeMap. From
    /// `shex` to `shacl`, `shapemap` becomes the targets of the shapes.
    #[cfg(feature = "conversion")]
    #[wasm_bindgen(js_name = convertSchemas)]
    #[allow(clippy::too_many_arguments)]
    pub fn convert_schemas(
        &mut self,
        schema: &str,
        #[wasm_bindgen(js_name = "inputMode")] input_mode: &str,
        #[wasm_bindgen(js_name = "outputMode")] output_mode: &str,
        #[wasm_bindgen(js_name = "inputFormat")] input_format: &str,
        #[wasm_bindgen(js_name = "outputFormat")] output_format: &str,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
        shape: Option<String>,
        #[wasm_bindgen(js_name = "vizEngine")] viz_engine: Option<String>,
        shapemap: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self.session.convert_schemas(
            schema,
            input_mode,
            output_mode,
            input_format,
            output_format,
            base.as_deref(),
            reader_mode.as_deref(),
            shape.as_deref(),
            viz_engine.as_deref(),
            shapemap.as_deref(),
        )?)
    }

    // DCTAP, rdf-config and service descriptions

    /// Loads a DCTAP profile (`csv` by default).
    #[cfg(feature = "dctap")]
    #[wasm_bindgen(js_name = readDctap)]
    pub fn read_dctap(&mut self, dctap: &str, format: Option<String>) -> Result<(), JsValue> {
        Ok(self.session.read_dctap(dctap, format.as_deref())?)
    }

    #[cfg(feature = "dctap")]
    #[wasm_bindgen(js_name = serializeDctap)]
    pub fn serialize_dctap(&self, format: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.serialize_dctap(format.as_deref())?)
    }

    /// Loads an rdf-config document (YAML).
    #[cfg(feature = "rdf-config")]
    #[wasm_bindgen(js_name = readRdfConfig)]
    pub fn read_rdf_config(&mut self, rdf_config: &str, format: Option<String>) -> Result<(), JsValue> {
        Ok(self.session.read_rdf_config(rdf_config, format.as_deref())?)
    }

    #[cfg(feature = "rdf-config")]
    #[wasm_bindgen(js_name = serializeRdfConfig)]
    pub fn serialize_rdf_config(&self, format: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.serialize_rdf_config(format.as_deref())?)
    }

    /// Loads a SPARQL service description, in RDF.
    #[wasm_bindgen(js_name = readServiceDescription)]
    pub fn read_service_description(
        &mut self,
        #[wasm_bindgen(js_name = "serviceDescription")] service_description: &str,
        format: Option<String>,
        base: Option<String>,
        #[wasm_bindgen(js_name = "readerMode")] reader_mode: Option<String>,
    ) -> Result<(), JsValue> {
        Ok(self.session.read_service_description(
            service_description,
            format.as_deref(),
            base.as_deref(),
            reader_mode.as_deref(),
        )?)
    }

    #[wasm_bindgen(js_name = serializeServiceDescription)]
    pub fn serialize_service_description(&self, format: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.serialize_service_description(format.as_deref())?)
    }

    // Property graph schemas

    /// Loads a property graph schema (PGSchemaC).
    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = readPgschema)]
    pub fn read_pgschema(&mut self, pgschema: &str, format: Option<String>) -> Result<(), JsValue> {
        Ok(self.session.read_pgschema(pgschema, format.as_deref())?)
    }

    /// Serializes the current property graph schema. The `plantuml`, `svg`, `png` and `html`
    /// formats draw it. With the `html` format, `vizEngine` selects the library that draws the
    /// page: `d3` (the default), `cytoscape` or `jointjs`.
    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = serializePgschema)]
    pub fn serialize_pgschema(
        &self,
        format: Option<String>,
        #[wasm_bindgen(js_name = "vizEngine")] viz_engine: Option<String>,
    ) -> Result<String, JsValue> {
        Ok(self
            .session
            .serialize_pgschema(format.as_deref(), viz_engine.as_deref())?)
    }

    /// Loads a type map, associating property graph nodes with schema types.
    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = readTypemap)]
    pub fn read_typemap(&mut self, typemap: &str) -> Result<(), JsValue> {
        Ok(self.session.read_typemap(typemap)?)
    }

    /// Validates the current property graph (loaded with `readData` in `pg`
    /// format) against the property graph schema, for the type map.
    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = validatePgschema, unchecked_return_type = "PgSchemaValidationReport")]
    pub fn validate_pgschema(&mut self) -> Result<JsValue, JsValue> {
        to_js(&self.session.validate_pgschema()?)
    }

    #[cfg(feature = "pgschema")]
    #[wasm_bindgen(js_name = serializePgschemaValidationResults)]
    pub fn serialize_pgschema_validation_results(&self, format: Option<String>) -> Result<String, JsValue> {
        Ok(self.session.serialize_pgschema_validation_results(format.as_deref())?)
    }
}

/// Validates RDF data against a ShExC schema for the associations in a
/// ShapeMap, in one call.
#[wasm_bindgen(js_name = validateShex, unchecked_return_type = "ShExValidationReport")]
pub fn validate_shex(
    data: &str,
    schema: &str,
    shapemap: &str,
    #[wasm_bindgen(js_name = "dataFormat")] data_format: Option<String>,
    base: Option<String>,
) -> Result<JsValue, JsValue> {
    to_js(&crate::validate_shex(
        data,
        schema,
        shapemap,
        data_format.as_deref(),
        base.as_deref(),
    )?)
}

/// Validates RDF data against a SHACL shapes graph, with the `native`
/// (default) or `sparql` engine, in one call.
#[wasm_bindgen(js_name = validateShacl, unchecked_return_type = "ShaclValidationReport")]
pub fn validate_shacl(
    data: &str,
    shapes: &str,
    #[wasm_bindgen(js_name = "dataFormat")] data_format: Option<String>,
    #[wasm_bindgen(js_name = "shapesFormat")] shapes_format: Option<String>,
    base: Option<String>,
    mode: Option<String>,
) -> Result<JsValue, JsValue> {
    to_js(&crate::validate_shacl(
        data,
        shapes,
        data_format.as_deref(),
        shapes_format.as_deref(),
        base.as_deref(),
        mode.as_deref(),
    )?)
}

/// Generates synthetic data from a ShEx, SHACL or PG-Schema schema
/// (`schemaFormat`: `shex`, `shacl` or `pgschema`), with an optional generator
/// configuration in TOML (`version = 2`).
#[cfg(feature = "generate")]
#[wasm_bindgen(js_name = generate, unchecked_return_type = "GeneratedData")]
pub fn generate(
    schema: &str,
    #[wasm_bindgen(js_name = "schemaFormat")] schema_format: &str,
    config: Option<String>,
    entities: Option<u32>,
    seed: Option<u32>,
) -> Result<JsValue, JsValue> {
    to_js(&crate::generate(
        schema,
        schema_format,
        config.as_deref(),
        entities.map(|n| n as usize),
        seed.map(u64::from),
    )?)
}

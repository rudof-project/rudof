use base64::{Engine as _, engine::general_purpose};
use rmcp::{
    ErrorData as McpError,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
};
use rudof_lib::formats::{DataFormat, HtmlExtraction, InputSpec, ResultDataFormat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::helpers::*;
use super::params::{DataFormatParam, HtmlExtractionParam, ImageFormatParam, ResultDataFormatParam};
use crate::service::{errors::*, mcp_service::RudofMcpService};

/// Request parameters for loading RDF data from various sources.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LoadRdfDataFromSourcesRequest {
    /// RDF data sources to load. Each entry can be a local file path (e.g. "/data/file.ttl"),
    /// a URL (e.g. "https://example.org/data.ttl"), or inline RDF text.
    /// Optional — omit or pass [] when using `endpoint` only.
    pub data: Option<Vec<String>>,

    /// Format of the data sources. Default: turtle. With `html`, rudof reads the
    /// RDF of the microdata, the RDFa and the JSON-LD in HTML pages; relative URLs in
    /// them resolve against `base`.
    pub data_format: Option<DataFormatParam>,

    /// Base IRI for resolving relative IRIs in the data. Example: "http://example.org/"
    pub base: Option<String>,

    /// The RDF to read from HTML data (`data_format: "html"`): `microdata`, `rdfa`,
    /// `jsonld`, or `any`, which merges them. Default: the server configuration, else `any`.
    pub html_extraction: Option<HtmlExtractionParam>,

    /// SPARQL endpoint URL to query live (e.g. "https://dbpedia.org/sparql").
    /// Results are NOT merged into the store; queried on demand by execute_sparql_query.
    /// When set, `data` may be omitted or [].
    pub endpoint: Option<String>,
}

/// Response after successfully loading RDF data.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LoadRdfDataFromSourcesResponse {
    /// Number of data sources that were processed
    pub sources_count: usize,
    /// RDF format that was used for parsing
    pub format: DataFormatParam,
    /// Total number of triples currently loaded in the datastore
    pub triple_count: usize,
}

/// Request parameters for exporting RDF data.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportRdfDataRequest {
    /// Serialization format for the output. Default: turtle.
    pub format: Option<ResultDataFormatParam>,
}

/// Response containing exported RDF data.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportRdfDataResponse {
    /// Serialized RDF data as a string
    pub data: String,
    /// RDF format used for serialization
    pub format: ResultDataFormatParam,
    /// Size of the serialized data in bytes
    pub size_bytes: usize,
}

/// Request parameters for generating an image visualization.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportImageRequest {
    /// Image format to generate.
    pub image_format: ImageFormatParam,
}

/// Response containing the generated image.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportImageResponse {
    /// Image format used
    pub image_format: ImageFormatParam,
    /// MIME type for the generated image
    pub mime_type: String,
    /// Binary image size in bytes
    pub size_bytes: usize,
}

/// Response containing a PlantUML diagram.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportPlantUmlResponse {
    /// PlantUML diagram source code
    pub plantuml_data: String,
    /// Size of the diagram in characters
    pub size: usize,
}

/// Empty request for tools that don't require parameters.
///
/// `deny_unknown_fields` makes the input schema a closed object, which is what
/// the specification recommends for a tool that takes no parameters.
#[expect(clippy::empty_structs_with_brackets)] // Do not remove or serde won't serialize the struct without brackets
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmptyRequest {}

/// Load RDF data from various sources into the server's datastore.
///
/// This function supports loading from:
/// - Local file paths
/// - HTTP/HTTPS URLs
/// - Raw RDF content as strings
///
/// # Errors
///
/// Returns a Tool Execution Error (for LLM self-correction) when:
/// - No data source is given
/// - A data source specification is invalid
///
/// Returns a Protocol Error when:
/// - Internal server errors occur during data loading
pub async fn load_rdf_data_from_sources_impl(
    service: &RudofMcpService,
    params: Parameters<LoadRdfDataFromSourcesRequest>,
) -> Result<CallToolResult, McpError> {
    let Parameters(LoadRdfDataFromSourcesRequest {
        data,
        data_format,
        base,
        html_extraction,
        endpoint,
    }) = params;
    let mut rudof = service.rudof.lock().await;

    let data_entries = data.unwrap_or_default();

    // Must have at least one source: either data entries or an endpoint.
    if data_entries.is_empty() && endpoint.is_none() {
        return Ok(ToolExecutionError::with_hint(
            "No data sources provided",
            "Pass file paths, URLs, or inline RDF in `data`, or set `endpoint` to a SPARQL endpoint URL. \
             Example endpoint-only call: {\"endpoint\": \"https://dbpedia.org/sparql\", \"data\": []}",
        )
        .into_call_tool_result());
    }

    // Parse data specifications - return Tool Execution Error for invalid input
    let data_specs: Vec<InputSpec> = match data_entries
        .iter()
        .map(|s| s.parse::<InputSpec>())
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(specs) => specs,
        Err(e) => {
            return Ok(ToolExecutionError::with_hint(
                format!("Invalid data specification: {e}"),
                "Provide valid file paths, URLs, or raw RDF content. \
                 If only querying a SPARQL endpoint, set endpoint and pass data: []",
            )
            .into_call_tool_result());
        },
    };

    let data_format = data_format.unwrap_or(DataFormatParam::Turtle);
    let parsed_data_format: DataFormat = data_format.into();
    let html_extraction: Option<HtmlExtraction> = html_extraction.map(Into::into);

    let mut data_loading = rudof
        .load_data()
        .with_data(&data_specs)
        .with_data_format(&parsed_data_format);
    if let Some(endpoint) = endpoint.as_deref() {
        data_loading = data_loading.with_endpoint(endpoint);
    }
    if let Some(base) = base.as_deref() {
        data_loading = data_loading.with_base(base);
    }
    if let Some(extraction) = &html_extraction {
        data_loading = data_loading.with_html_extraction(extraction);
    }
    data_loading.execute().map_err(|e| {
        internal_error(
            "RDF load error",
            e.to_string(),
            Some(json!({"operation":"load_rdf_data_from_sources_impl","phase":"get_data_rudof"})),
        )
    })?;

    // Serialize to N-Triples once — reused for triple counting AND state persistence.
    let mut ntriples_buffer = Vec::new();
    rudof
        .serialize_data(&mut ntriples_buffer)
        .with_result_data_format(&ResultDataFormat::NTriples)
        .execute()
        .map_err(|e| {
            internal_error(
                "RDF count error",
                e.to_string(),
                Some(json!({"operation":"load_rdf_data_from_sources_impl","phase":"serialize_for_count"})),
            )
        })?;

    let ntriples = String::from_utf8(ntriples_buffer).map_err(|e| {
        internal_error(
            "Conversion error",
            e.to_string(),
            Some(json!({"operation":"load_rdf_data_from_sources_impl","phase":"utf8_count_conversion"})),
        )
    })?;
    let triple_count = RudofMcpService::count_triples_in_ntriples(&ntriples);

    let sources_count = data_specs.len();
    let response = LoadRdfDataFromSourcesResponse {
        sources_count,
        format: data_format,
        triple_count,
    };

    let structured = serialize_structured(&response, "load_rdf_data_from_sources_impl")?;

    let summary = format!(
        "Successfully loaded RDF data from {sources_count} source(s) in {data_format} format. Total triples: {triple_count}"
    );

    let mut result = CallToolResult::success(vec![ContentBlock::text(summary)]);
    result.structured_content = Some(structured);

    // Explicitly release the Mutex lock before the async persist_state_with() call.
    // persist_state_with() re-acquires the lock internally; holding it here would deadlock.
    drop(rudof);

    // Persist state for Docker ephemeral container support, reusing the N-Triples
    // string we already serialized above to avoid a redundant serialization pass.
    if let Err(e) = service.persist_state_with(Some(ntriples)).await {
        tracing::warn!("Failed to persist state after loading RDF data: {}", e);
    }

    Ok(result)
}

/// Export the current RDF data in the specified format.
///
/// # Errors
///
/// Returns a Protocol Error for internal serialization failures.
pub async fn export_rdf_data_impl(
    service: &RudofMcpService,
    params: Parameters<ExportRdfDataRequest>,
) -> Result<CallToolResult, McpError> {
    let Parameters(ExportRdfDataRequest { format }) = params;
    let mut rudof = service.rudof.lock().await;
    let format = format.unwrap_or(ResultDataFormatParam::Turtle);
    let parsed_format: ResultDataFormat = format.into();

    let mut v = Vec::new();
    rudof
        .serialize_data(&mut v)
        .with_result_data_format(&parsed_format)
        .execute()
        .map_err(|e| {
            internal_error(
                "Serialization error",
                e.to_string(),
                Some(json!({"operation":"export_rdf_data_impl", "phase":"serialize_data"})),
            )
        })?;

    let size_bytes = v.len();
    let serialized = String::from_utf8(v).map_err(|e| {
        internal_error(
            "Conversion error",
            e.to_string(),
            Some(json!({"operation":"export_rdf_data_impl", "phase":"utf8_conversion"})),
        )
    })?;
    let response = ExportRdfDataResponse {
        data: serialized.clone(),
        format,
        size_bytes,
    };

    let structured = serialize_structured(&response, "export_rdf_data_impl")?;

    let preview = code_block_preview(format.as_str(), &serialized, DEFAULT_CONTENT_PREVIEW_CHARS);
    let summary = format!("RDF export completed.\nFormat: {format}\nSize: {size_bytes} bytes");
    let mut result = CallToolResult::success(vec![
        ContentBlock::text(summary),
        ContentBlock::text(format!("## Data Preview\n\n{preview}")),
    ]);
    result.structured_content = Some(structured);

    Ok(result)
}

/// Generate a PlantUML diagram of the current RDF graph.
///
/// The diagram shows the structure of the RDF data including
/// subjects, predicates, and objects.
pub async fn export_plantuml_impl(
    service: &RudofMcpService,
    _params: Parameters<EmptyRequest>,
) -> Result<CallToolResult, McpError> {
    let mut rudof = service.rudof.lock().await;
    let mut v = Vec::new();

    rudof
        .serialize_data(&mut v)
        .with_result_data_format(&ResultDataFormat::PlantUML)
        .execute()
        .map_err(|e| {
            internal_error(
                "Serialization error",
                e.to_string(),
                Some(json!({"operation":"export_plantuml_impl", "phase":"serialize_data"})),
            )
        })?;

    let str = String::from_utf8(v).map_err(|e| {
        internal_error(
            "Conversion error",
            e.to_string(),
            Some(json!({"operation":"export_plantuml_impl", "phase":"utf8_conversion"})),
        )
    })?;
    let size = str.len();
    let response = ExportPlantUmlResponse {
        plantuml_data: str.clone(),
        size,
    };

    let structured = serialize_structured(&response, "export_plantuml_impl")?;

    let preview = code_block_preview("plantuml", &str, DEFAULT_CONTENT_PREVIEW_CHARS);
    let summary = format!("PlantUML export completed. Size: {size} chars");
    let mut result = CallToolResult::success(vec![
        ContentBlock::text(summary),
        ContentBlock::text(format!("## Diagram Preview\n\n{preview}")),
    ]);
    result.structured_content = Some(structured);

    Ok(result)
}

/// Generate a visual image of the RDF graph.
///
/// # Errors
///
/// Returns a Tool Execution Error for rendering failures, which usually mean
/// PlantUML is not installed.
pub async fn export_image_impl(
    service: &RudofMcpService,
    params: Parameters<ExportImageRequest>,
) -> Result<CallToolResult, McpError> {
    let Parameters(ExportImageRequest { image_format }) = params;
    let mut rudof = service.rudof.lock().await;
    let format: ResultDataFormat = image_format.into();

    let mut v = Vec::new();

    if let Err(e) = rudof.serialize_data(&mut v).with_result_data_format(&format).execute() {
        return Ok(ToolExecutionError::with_hint(
            format!("Failed to render the RDF graph as {image_format}: {e}"),
            "Load RDF data first if there is none. Rendering also needs PlantUML: set the PLANTUML \
             environment variable to plantuml.jar, or call export_plantuml for the diagram source.",
        )
        .into_call_tool_result());
    }

    let size_bytes = v.len();
    let base64_data = general_purpose::STANDARD.encode(&v);
    let mime_type = image_format.mime_type();

    let response = ExportImageResponse {
        image_format,
        mime_type: mime_type.to_owned(),
        size_bytes,
    };

    let structured = serialize_structured(&response, "export_image_impl")?;

    let summary = format!("Image generated successfully ({image_format} format, {size_bytes} bytes)");

    let mut result = CallToolResult::success(vec![
        ContentBlock::text(summary),
        ContentBlock::image(base64_data, mime_type),
    ]);
    result.structured_content = Some(structured);

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn export_image_reports_a_rendering_failure_as_a_tool_error() {
        let service = RudofMcpService::new();

        let result = export_image_impl(
            &service,
            Parameters(ExportImageRequest {
                image_format: ImageFormatParam::Svg,
            }),
        )
        .await
        .expect("a rendering failure should be a tool error, not a protocol error");

        assert_eq!(result.is_error, Some(true));
    }
}

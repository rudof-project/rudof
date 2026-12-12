//! Rules tools: `infer_rdf`.
//!
//! This mirrors the `rudof infer` command: it loads SPARQL 1.2 RL rules and
//! infers RDF triples from the loaded data.

use rmcp::{
    ErrorData as McpError,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
};
use rudof_lib::formats::{InferenceStrategy, ResultDataFormat, RulesFormat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::Cursor;

use super::helpers::*;
use super::params::{InferenceStrategyParam, ResultDataFormatParam, RulesFormatParam};
use crate::service::errors::internal_error;
use crate::service::mcp_service::RudofMcpService;

/// Request parameters for inferring RDF triples with rules.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct InferRdfRequest {
    /// SPARQL 1.2 RL rules. Accepts inline rules, a URL, or a local file path.
    /// Example: "PREFIX : <http://example.org/>\nRULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }"
    pub rules: String,

    /// Format of the rules. Default: srl.
    pub rules_format: Option<RulesFormatParam>,

    /// Base IRI for resolving relative IRIs in the rules. Example: "http://example.org/"
    pub base_rules: Option<String>,

    /// How the rules are evaluated. Default: naive.
    pub strategy: Option<InferenceStrategyParam>,

    /// RDF format of the inferred triples. Default: turtle.
    pub result_format: Option<ResultDataFormatParam>,
}

/// Response with the triples inferred by the rules.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct InferRdfResponse {
    /// Number of inferred triples. The triples of the data are not counted.
    pub triples: usize,
    /// The inferred triples, in `result_format`.
    pub results: String,
    /// Format of the inferred triples
    pub result_format: ResultDataFormatParam,
    /// Size of the results in bytes
    pub result_size_bytes: usize,
}

/// Load SPARQL 1.2 RL rules and infer RDF triples from the loaded data.
///
/// The rules stay loaded in the session until `reset_session_state` clears them.
/// The inferred triples are returned, not added to the data.
///
/// # Errors
///
/// Returns a Tool Execution Error when the rules cannot be read, parsed or
/// compiled, or when the inference fails.
pub async fn infer_rdf_impl(
    service: &RudofMcpService,
    Parameters(InferRdfRequest {
        rules,
        rules_format,
        base_rules,
        strategy,
        result_format,
    }): Parameters<InferRdfRequest>,
) -> Result<CallToolResult, McpError> {
    let rules_spec = match resolve_spec(&rules, "rules") {
        Ok(value) => value,
        Err(e) => return Ok(e.into_call_tool_result()),
    };
    let rules_format: RulesFormat = rules_format.unwrap_or(RulesFormatParam::Srl).into();
    let strategy: InferenceStrategy = strategy.unwrap_or(InferenceStrategyParam::Naive).into();
    let result_format = result_format.unwrap_or(ResultDataFormatParam::Turtle);
    let parsed_result_format: ResultDataFormat = result_format.into();

    let mut rudof = service.rudof.lock().await;

    let mut loading = rudof.load_rules(&rules_spec).with_rules_format(&rules_format);
    if let Some(base_rules) = base_rules.as_deref() {
        loading = loading.with_base(base_rules);
    }
    if let Err(e) = loading.execute() {
        return Ok(ToolExecutionError::with_hint(
            format!("Failed to load the rules: {e}"),
            "Check the rules content and the rules_format parameter",
        )
        .into_call_tool_result());
    }

    let mut output_buffer = Cursor::new(Vec::new());
    let report = match rudof
        .serialize_inference(&mut output_buffer)
        .with_strategy(&strategy)
        .with_result_format(&parsed_result_format)
        .execute()
    {
        Ok(report) => report,
        Err(e) => {
            return Ok(ToolExecutionError::with_hint(
                format!("Failed to infer triples: {e}"),
                "Check that the rules apply to the loaded data, and that result_format is an RDF format",
            )
            .into_call_tool_result());
        },
    };

    let output_str = String::from_utf8(output_buffer.into_inner()).map_err(|e| {
        internal_error(
            "Conversion error",
            e.to_string(),
            Some(json!({"operation":"infer_rdf_impl","phase":"utf8_conversion"})),
        )
    })?;

    let response = InferRdfResponse {
        triples: report.triples,
        result_size_bytes: output_str.len(),
        results: output_str,
        result_format,
    };
    let structured = serialize_structured(&response, "infer_rdf_impl")?;

    let summary = format!(
        "Rules applied.\nInferred triples: {}\nResult format: {result_format}\nResult size: {} bytes",
        response.triples, response.result_size_bytes
    );
    let results_preview = code_block_preview("text", &response.results, DEFAULT_CONTENT_PREVIEW_CHARS);

    let mut result = CallToolResult::success(vec![
        ContentBlock::text(summary),
        ContentBlock::text(format!("## Results Preview\n\n{results_preview}")),
    ]);
    result.structured_content = Some(structured);

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rudof_lib::formats::{DataFormat, InputSpec};

    const DATA: &str = "<http://example.org/alice> <http://example.org/parent> <http://example.org/bob> .\n\
                        <http://example.org/bob> <http://example.org/parent> <http://example.org/carol> .";

    const RULES: &str = "PREFIX : <http://example.org/>\n\
                         RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }\n\
                         RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }";

    async fn service_with_data() -> RudofMcpService {
        let service = RudofMcpService::new();
        service
            .rudof
            .lock()
            .await
            .load_data()
            .with_data(&[InputSpec::Str(DATA.to_owned())])
            .with_data_format(&DataFormat::NTriples)
            .execute()
            .expect("loading inline test data should succeed");
        service
    }

    fn request(rules: &str, result_format: Option<ResultDataFormatParam>) -> Parameters<InferRdfRequest> {
        Parameters(InferRdfRequest {
            rules: rules.to_owned(),
            rules_format: None,
            base_rules: None,
            strategy: None,
            result_format,
        })
    }

    #[tokio::test]
    async fn the_inferred_triples_come_back_with_their_count() {
        let service = service_with_data().await;
        let result = infer_rdf_impl(&service, request(RULES, Some(ResultDataFormatParam::NTriples)))
            .await
            .expect("inference should not fail at the protocol level");

        assert_ne!(result.is_error, Some(true));
        let response: InferRdfResponse =
            serde_json::from_value(result.structured_content.expect("the tool reports structured content"))
                .expect("the structured content should be an InferRdfResponse");
        assert_eq!(response.triples, 3);
        assert_eq!(response.result_format, ResultDataFormatParam::NTriples);
        assert!(
            response
                .results
                .contains("<http://example.org/alice> <http://example.org/ancestor> <http://example.org/carol> ."),
            "{}",
            response.results
        );
        assert!(!response.results.contains("<http://example.org/parent>"));
    }

    #[tokio::test]
    async fn the_rules_stay_loaded_in_the_session() {
        let service = service_with_data().await;
        infer_rdf_impl(&service, request(RULES, None))
            .await
            .expect("inference should not fail at the protocol level");

        assert!(service.rudof.lock().await.has_rules());
    }

    #[tokio::test]
    async fn reset_session_state_clears_the_rules() {
        use crate::service::tools::session_tools_impl::{
            ResetSessionStateRequest, ResetTarget, reset_session_state_impl,
        };

        let service = service_with_data().await;
        infer_rdf_impl(&service, request(RULES, None))
            .await
            .expect("inference should not fail at the protocol level");
        reset_session_state_impl(
            &service,
            Parameters(ResetSessionStateRequest {
                targets: Some(vec![ResetTarget::Rules]),
            }),
        )
        .await
        .expect("the reset should succeed");

        assert!(!service.rudof.lock().await.has_rules());
    }

    #[tokio::test]
    async fn bad_rules_are_a_tool_error() {
        let service = service_with_data().await;
        let result = infer_rdf_impl(&service, request("RULE { ?x", None))
            .await
            .expect("bad rules should not fail at the protocol level");

        assert_eq!(result.is_error, Some(true));
    }
}

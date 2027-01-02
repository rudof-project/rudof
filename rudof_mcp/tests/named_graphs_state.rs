//! The saved state of the server keeps the named graphs. It is the only test of this file, because it
//! sets an environment variable of the process.

#![cfg(not(target_family = "wasm"))]

#[cfg(test)]
mod tests {
    use rmcp::handler::server::wrapper::Parameters;
    use rudof_mcp::service::RudofMcpService;
    use serde_json::json;

    #[tokio::test]
    async fn the_saved_state_keeps_the_named_graphs() {
        let folder = tempfile::tempdir().unwrap();
        // SAFETY: this is the only test of the process, and no other thread reads the environment yet
        unsafe {
            std::env::set_var("RUDOF_MCP_STATE_PATH", folder.path().join("state.json"));
        }

        let trig = "PREFIX : <http://example.org/> :g { :alice :knows :bob }";
        let request = serde_json::from_value(json!({"data": [trig], "data_format": "trig"})).unwrap();
        RudofMcpService::new()
            .load_rdf_data_from_sources(Parameters(request))
            .await
            .unwrap();

        let restored = RudofMcpService::new();
        let request = serde_json::from_value(json!({"format": "nquads"})).unwrap();
        let result = restored.export_rdf_data(Parameters(request)).await.unwrap();
        let text = serde_json::to_string(&result).unwrap();
        assert!(text.contains("<http://example.org/g>"), "{text}");
    }
}

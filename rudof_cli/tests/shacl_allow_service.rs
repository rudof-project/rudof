#![cfg(not(target_family = "wasm"))]

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    /// No query runs, so there are no requests to the service of the example.
    #[test]
    fn allow_service_false_rejects_the_shapes_with_service() {
        for command in [
            &["shacl-validate", "--shapes"][..],
            &["validate", "-M", "shacl", "-f", "turtle", "--schema"][..],
        ] {
            let output = Command::new(env!("CARGO_BIN_EXE_rudof"))
                .args(command)
                .args([
                    "examples/shacl/service_shapes.ttl",
                    "examples/shacl/service_data.ttl",
                    "--allow-service",
                    "false",
                ])
                .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
                .stdin(Stdio::null())
                .output()
                .expect("failed to run rudof");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "{command:?}");
            assert!(stderr.contains("allow_service is false"), "{command:?}: {stderr}");
        }
    }
}

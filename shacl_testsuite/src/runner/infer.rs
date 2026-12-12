use crate::TestSuiteError;
use crate::manifest::{ExpectedInference, InferManifest, InferTest};
use crate::runner::TestOutcome;
use oxrdf::Graph;
use rudof_rdf::rdf_impl::is_isomorphic;
use shacl::ir::IRSchema;
use shacl::rdf::ShaclParser;
use std::path::Path;

/// Runs every `sht:Infer` entry of the manifest at `path`
pub fn infer_outcome(path: &Path) -> TestOutcome {
    infer_outcome_inner(path).unwrap_or_else(|e| TestOutcome::Failed(e.to_string()))
}

fn infer_outcome_inner(path: &Path) -> Result<TestOutcome, TestSuiteError> {
    let mut manifest = InferManifest::new(path)?;
    for test in manifest.collect_tests()? {
        let actual = execute(&test);
        let failed = match (&test.expected, actual) {
            (ExpectedInference::Failure, Err(_)) => None,
            (ExpectedInference::Failure, Ok(actual)) => Some(format!(
                "expected a failure, got the inferred triples\n{}",
                show(&actual)
            )),
            (ExpectedInference::Graph(_), Err(e)) => Some(format!("expected inferred triples, got a failure: {e}")),
            (ExpectedInference::Graph(expected), Ok(actual)) => (!is_isomorphic(&actual, expected)).then(|| {
                format!(
                    "the inferred triples are not the expected ones\n--- expected\n{}--- actual\n{}",
                    show(expected),
                    show(&actual)
                )
            }),
        };
        if let Some(message) = failed {
            return Ok(TestOutcome::Failed(message));
        }
    }
    Ok(TestOutcome::Passed)
}

/// Parses the rules, compiles them and executes them on the data
fn execute(test: &InferTest) -> Result<Graph, String> {
    let ast = ShaclParser::new(test.shapes.clone())
        .parse()
        .map_err(|e| e.to_string())?;
    let ir = IRSchema::compile(&ast).map_err(|e| e.to_string())?;
    shacl::rules::infer(&ir, &test.data)
        .map(shacl::rules::InferenceGraph::into_graph)
        .map_err(|e| e.to_string())
}

/// The triples of `graph`, one per line, sorted
fn show(graph: &Graph) -> String {
    let mut lines: Vec<String> = graph.iter().map(|t| format!("{t} .\n")).collect();
    lines.sort();
    lines.concat()
}

use crate::TestSuiteError;
use crate::manifest::{ExpectedInference, InferManifest, InferTest, ManifestTestEntry};
use crate::runner::one_line;
use oxrdf::Graph;
use rudof_rdf::rdf_impl::is_isomorphic;
use shacl::ir::IRSchema;
use shacl::rdf::ShaclParser;

/// Runs a `sht:Infer` test. The result is the reason of the failure.
pub(super) fn run(entry: &ManifestTestEntry) -> Result<Option<String>, TestSuiteError> {
    let test = InferManifest::new(&entry.path)?.test_at(entry.index)?;
    Ok(match (&test.expected, execute(&test)) {
        (ExpectedInference::Failure, Err(_)) => None,
        (ExpectedInference::Failure, Ok(actual)) => {
            Some(format!("expected a failure, got inferred triples\n{}", show(&actual)))
        },
        (ExpectedInference::Graph(_), Err(e)) => {
            Some(format!("expected inferred triples, got a failure: {}", one_line(e)))
        },
        (ExpectedInference::Graph(expected), Ok(actual)) => (!is_isomorphic(&actual, expected)).then(|| {
            format!(
                "the inferred triples are not the expected ones\n--- Expected ---\n{}--- Actual ---\n{}",
                show(expected),
                show(&actual)
            )
        }),
    })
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

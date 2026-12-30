use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, NodeExprManifest};
use crate::runner::one_line;
use oxrdf::Term;

/// Runs a `sht:EvalNodeExpr` test. The result is the reason of the failure.
pub(super) fn run(entry: &ManifestTestEntry) -> Result<Option<String>, TestSuiteError> {
    let mut manifest = NodeExprManifest::new(&entry.path)?;
    let test = manifest.test_at(entry.index)?;

    let (actual, expected) = match (manifest.evaluate(&test)?, &test.expected) {
        (Ok(actual), Some(expected)) => (actual, expected),
        (Err(_), None) => return Ok(None),
        (Ok(actual), None) => {
            return Ok(Some(format!(
                "expected a failure, got output nodes\nActual:   {}",
                show(&actual)
            )));
        },
        (Err(e), Some(expected)) => {
            return Ok(Some(format!(
                "expected output nodes, got a failure: {}\nExpected: {}",
                one_line(e),
                show(expected)
            )));
        },
    };

    let equals = if test.ignore_order {
        let sorted = |terms: &[Term]| {
            let mut terms: Vec<_> = terms.iter().map(ToString::to_string).collect();
            terms.sort();
            terms
        };
        sorted(&actual) == sorted(expected)
    } else {
        &actual == expected
    };

    Ok((!equals).then(|| {
        format!(
            "the output nodes are not the expected ones\nExpected: {}\nActual:   {}",
            show(expected),
            show(&actual)
        )
    }))
}

/// The terms, as a Turtle list
fn show(terms: &[Term]) -> String {
    let terms: String = terms.iter().map(|t| format!("{t} ")).collect();
    format!("( {terms})")
}

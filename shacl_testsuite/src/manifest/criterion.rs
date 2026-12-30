/// The conformance criteria of the SHACL 1.2 test suite, in the order of the W3C page
const CRITERIA: [&str; 6] = [
    "Core",
    "InferenceRules",
    "NodeExpr",
    "SPARQLValidation",
    "SPARQLNodeExpr",
    "SPARQLCustomFunctions",
];

/// The position of a criterion in the W3C page. An unknown criterion is after the others.
pub fn criterion_rank(criterion: &str) -> usize {
    CRITERIA.iter().position(|c| *c == criterion).unwrap_or(CRITERIA.len())
}

/// The criterion of a test without `mf:requires`, from its folder
pub(crate) fn default_criterion(key: &str) -> &'static str {
    match key.split('/').next() {
        Some("core") => "Core",
        Some("inference-rules") => "InferenceRules",
        Some("node-expr") => "NodeExpr",
        _ => "Unspecified",
    }
}

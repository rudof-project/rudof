//! Runs the W3C Microdata to RDF test suite (<https://w3c.github.io/microdata-rdf/tests/>).
//!
//! The suite is the `tests/microdata-rdf` git submodule. Each manifest entry becomes one test,
//! and `manifest_entries_are_all_tested` makes sure that the list below matches the manifest.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use rudof_microdata::{MicrodataParser, Registry};
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use serde_json::Value;

/// The URL where the suite is published. Relative URLs in the tests resolve against it.
const SUITE_BASE: &str = "https://w3c.github.io/microdata-rdf/tests/";
const DEFAULT_REGISTRY: &str = "http://www.w3.org/ns/md";

/// Errors in the expected results of the suite, as (test, wrong text, right text).
const ERRATA: &[(&str, &str, &str)] = &[
    // The result predates the move of the suite to HTTPS: `/author/...` resolves against
    // the https base of the suite.
    (
        "sdo_eg_md_11",
        "<http://w3c.github.io/author/",
        "<https://w3c.github.io/author/",
    ),
];

fn suite_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/microdata-rdf")
}

fn read_suite_file(relative: &str) -> String {
    let path = suite_dir().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "Cannot read {}: {e}. Run `git submodule update --init --recursive`.",
            path.display()
        )
    })
}

fn manifest_entries() -> Vec<Value> {
    let manifest: Value = serde_json::from_str(&read_suite_file("tests/manifest.jsonld")).unwrap();
    manifest["@graph"][0]["entries"].as_array().unwrap().clone()
}

/// Tests with a `registry` use the registry at that URL, which the suite has in `ns/md.json`.
/// The other tests use the artificial vocabularies of `tests/test-registry.json`.
fn registry_for(entry: &Value) -> Registry {
    let json = match entry["registry"].as_str() {
        Some(DEFAULT_REGISTRY) => read_suite_file("ns/md.json"),
        Some(other) => panic!("Unknown registry {other}"),
        None => read_suite_file("tests/test-registry.json"),
    };
    Registry::from_json(&json).unwrap()
}

fn sorted_ntriples(graph: &OxigraphInMemory) -> String {
    let mut out = Vec::new();
    graph.serialize(&RDFFormat::NTriples, &mut out).unwrap();
    let mut lines: Vec<&str> = std::str::from_utf8(&out).unwrap().lines().collect();
    lines.sort_unstable();
    lines.join("\n")
}

fn run(id: &str) {
    let entry = manifest_entries()
        .into_iter()
        .find(|e| e["@id"].as_str() == Some(&format!("#{id}")))
        .unwrap_or_else(|| panic!("No manifest entry #{id}"));
    let action = entry["action"].as_str().unwrap();
    let base = format!("{SUITE_BASE}{action}");
    let html = read_suite_file(&format!("tests/{action}"));
    let parser = MicrodataParser::new(&base).unwrap().with_registry(registry_for(&entry));
    let result = parser.parse(&html);
    let types: Vec<&str> = entry["@type"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let comment = entry["comment"].as_str().unwrap_or_default();

    if types.contains(&"rdft:TestMicrodataNegativeSyntax") {
        assert!(
            result.is_err(),
            "{id} ({comment}): expected an error, got:\n{}",
            sorted_ntriples(&result.unwrap())
        );
        return;
    }

    let actual = result.unwrap_or_else(|e| panic!("{id} ({comment}): {e}"));
    let expected_file = entry["result"].as_str().unwrap();
    let mut expected_turtle = read_suite_file(&format!("tests/{expected_file}"));
    for (_, wrong, right) in ERRATA.iter().filter(|(test, _, _)| *test == id) {
        assert!(expected_turtle.contains(wrong), "{id}: the erratum no longer applies");
        expected_turtle = expected_turtle.replace(wrong, right);
    }
    let expected =
        OxigraphInMemory::from_str(&expected_turtle, &RDFFormat::Turtle, Some(&base), &ReaderMode::Strict).unwrap();
    assert!(
        actual.is_isomorphic(&expected),
        "{id} ({comment}): graphs differ\n--- expected\n{}\n--- actual\n{}",
        sorted_ntriples(&expected),
        sorted_ntriples(&actual)
    );
}

macro_rules! microdata_tests {
    ($($id:ident),* $(,)?) => {
        const TESTED: &[&str] = &[$(stringify!($id)),*];
        $(
            #[test]
            fn $id() {
                run(stringify!($id));
            }
        )*
    };
}

#[cfg(test)]
mod test {
    use super::*;

    microdata_tests!(
        test0001,
        test0002,
        test0003,
        test0004,
        test0005,
        test0006,
        test0007,
        test0008,
        test0009,
        test0010,
        test0011,
        test0012,
        test0013,
        test0014,
        test0015,
        sdo_eg_md_1,
        sdo_eg_md_2,
        sdo_eg_md_3,
        sdo_eg_md_4,
        sdo_eg_md_5,
        sdo_eg_md_6,
        sdo_eg_md_7,
        sdo_eg_md_8,
        sdo_eg_md_9,
        sdo_eg_md_10,
        sdo_eg_md_11,
        sdo_eg_md_12,
        sdo_eg_md_13,
        sdo_eg_md_14,
        sdo_eg_md_15,
        sdo_eg_md_16,
        sdo_eg_md_17,
        sdo_eg_md_18,
        sdo_eg_md_19,
        sdo_eg_md_20,
        sdo_eg_md_21,
        sdo_eg_md_22,
        sdo_eg_md_23,
        sdo_eg_md_24,
        sdo_eg_md_25,
        sdo_eg_md_26,
        sdo_eg_md_27,
        sdo_eg_md_28,
        sdo_eg_md_29,
        sdo_eg_md_30,
        test0046,
        test0047,
        test0048,
        test0049,
        test0050,
        test0051,
        test0052,
        test0053,
        test0054,
        test0055,
        test0056,
        test0057,
        test0058,
        test0059,
        test0060,
        test0061,
        test0062,
        test0063,
        test0064,
        test0065,
        test0066,
        test0067,
        test0068,
        test0069,
        test0070,
        test0071,
        test0073,
        test0074,
        test0075,
        test0076,
        test0077,
        test0078,
        test0079,
        test0080,
        test0081,
        test0082,
        test0083,
        test0084,
        test0085,
    );

    #[test]
    fn manifest_entries_are_all_tested() {
        let in_manifest: BTreeSet<String> = manifest_entries()
            .iter()
            .map(|e| e["@id"].as_str().unwrap().trim_start_matches('#').to_owned())
            .collect();
        let tested: BTreeSet<String> = TESTED.iter().map(|s| s.to_string()).collect();
        assert_eq!(in_manifest, tested);
    }
}

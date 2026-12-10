//! Runs the HTML tests of the JSON-LD 1.1 test suite
//! (<https://w3c.github.io/json-ld-api/tests/html-manifest.html>).
//!
//! The suite is the `tests/json-ld-api` git submodule. Each manifest entry is one test, and
//! `manifest_entries_are_all_tested` makes sure that the list below matches the manifest.
//!
//! rudof works with RDF, so the runner compares RDF graphs. Expansion, compaction and
//! flattening keep the RDF of a document, so the RDF of the extracted JSON-LD must be
//! isomorphic to the RDF of the expected output. Named graphs are merged into the default
//! graph on both sides, as rudof reads them.

use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use rudof_jsonld::JsonLdHtmlParser;
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use serde_json::Value;

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/json-ld-api/tests")
}

fn read_suite_file(relative: &str) -> String {
    let path = tests_dir().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "Cannot read {}: {e}. Run `git submodule update --init --recursive`.",
            path.display()
        )
    })
}

fn manifest() -> Value {
    serde_json::from_str(&read_suite_file("html-manifest.jsonld")).unwrap()
}

fn ntriples(graph: &OxigraphInMemory) -> String {
    let mut out = Vec::new();
    graph.serialize(&RDFFormat::NTriples, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The RDF of the expected result: N-Quads for `toRdf` tests, JSON-LD for the others.
fn expected_graph(file: &str, base: &str) -> OxigraphInMemory {
    let content = read_suite_file(file);
    let format = if Path::new(file)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nq"))
    {
        RDFFormat::NQuads
    } else {
        RDFFormat::JsonLd
    };
    OxigraphInMemory::from_reader(
        &mut Cursor::new(content.into_bytes()),
        file,
        &format,
        Some(base),
        &ReaderMode::Strict,
    )
    .unwrap_or_else(|e| panic!("Cannot read the expected result {file}: {e}"))
}

fn run(id: &str) {
    let manifest = manifest();
    let suite_base = manifest["baseIri"].as_str().unwrap();
    let entry = manifest["sequence"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["@id"].as_str() == Some(&format!("#{id}")))
        .unwrap_or_else(|| panic!("No manifest entry #{id}"))
        .clone();
    let types: Vec<&str> = entry["@type"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let name = entry["name"].as_str().unwrap_or_default();
    let input = entry["input"].as_str().unwrap();
    let (file, fragment) = match input.split_once('#') {
        Some((file, fragment)) => (file, Some(fragment)),
        None => (input, None),
    };
    let option = &entry["option"];
    // The `base` option replaces the URL of the document as its base IRI.
    let base = option["base"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{suite_base}{file}"));
    // `toRdf` reads all the script elements by default, the other algorithms only the first.
    let extract_all_scripts = option["extractAllScripts"]
        .as_bool()
        .unwrap_or(types.contains(&"jld:ToRDFTest"));

    let mut parser = JsonLdHtmlParser::new(&base)
        .unwrap()
        .with_extract_all_scripts(extract_all_scripts);
    if let Some(fragment) = fragment {
        parser = parser.with_fragment(fragment);
    }
    let html = read_suite_file(file);
    let result = parser.parse(&html);

    if types.contains(&"jld:NegativeEvaluationTest") {
        let expected_code = entry["expectErrorCode"].as_str().unwrap();
        match result {
            Ok(graph) => panic!("{id} ({name}): expected '{expected_code}', got:\n{}", ntriples(&graph)),
            Err(e) => assert_eq!(e.code(), Some(expected_code), "{id} ({name}): {e}"),
        }
        return;
    }

    let actual = result.unwrap_or_else(|e| panic!("{id} ({name}): {e}"));
    let expect = entry["expect"].as_str().unwrap();
    let expected = expected_graph(expect, &base);
    // An empty expected graph must come from an empty result, not from triples that the
    // reader dropped.
    if expected.is_empty() {
        let raw = read_suite_file(expect);
        assert!(
            matches!(raw.trim(), "" | "[]"),
            "{id}: the expected result {expect} gives no triples"
        );
    }
    assert!(
        actual.is_isomorphic(&expected),
        "{id} ({name}): graphs differ\n--- expected\n{}--- actual\n{}",
        ntriples(&expected),
        ntriples(&actual)
    );
}

macro_rules! html_tests {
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

    html_tests!(
        te001, tex01, te002, te003, te004, te005, te006, te007, te010, te011, te012, te013, te014, te015, te016, te017,
        te018, te019, te020, te021, te022, tc001, tc002, tc003, tc004, tf001, tf002, tf003, tf004, tf005, tr001, tr002,
        tr003, tr004, tr005, tr006, tr007, tr010, tr011, tr012, tr013, tr014, tr015, tr016, tr017, tr018, tr019, tr020,
        tr021, tr022,
    );

    #[test]
    fn manifest_entries_are_all_tested() {
        let in_manifest: BTreeSet<String> = manifest()["sequence"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["@id"].as_str().unwrap().trim_start_matches('#').to_owned())
            .collect();
        let tested: BTreeSet<String> = TESTED.iter().map(|s| s.to_string()).collect();
        assert_eq!(in_manifest, tested);
    }
}

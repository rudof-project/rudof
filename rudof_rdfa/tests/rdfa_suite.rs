//! Runs the RDFa 1.1 test suite (<https://rdfa.info/test-suite/>) for HTML5.
//!
//! The suite is the `tests/rdfa-website` git submodule. Its tests are templates: this runner
//! builds the HTML5 document of each test as the suite site does, extracts its RDF, and runs
//! the SPARQL ASK query of the test on the result.
//!
//! Each manifest entry for RDFa 1.1 in HTML5 is one test. `manifest_entries_are_all_tested`
//! makes sure that the list below matches the manifest.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use regex::Regex;
use rudof_rdf::rdf_core::query::QueryRDF;
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdfa::RdfaParser;

/// The folder of the HTML5 tests on the suite site. Relative IRIs resolve against it.
const TCPATH: &str = "http://rdfa.info/test-suite/test-cases/rdfa1.1/html5";

fn suite_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/rdfa-website")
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

/// A test of the manifest that applies to RDFa 1.1 in HTML5.
struct Entry {
    id: String,
    expected: bool,
}

fn manifest_entries() -> Vec<Entry> {
    let manifest = read_suite_file("manifest.ttl");
    let id = Regex::new(r"^<test-cases/(\d{4})>").unwrap();
    let mut entries: Vec<Entry> = Vec::new();
    for block in manifest.split("\n<test-cases/").map(|b| format!("<test-cases/{b}")) {
        let Some(captures) = id.captures(&block) else {
            continue;
        };
        if !block.contains(r#""rdfa1.1""#) || !block.contains(r#""html5""#) {
            continue;
        }
        let id = captures[1].to_string();
        // The manifest lists 0269 twice, with the same document.
        if entries.iter().any(|e| e.id == id) {
            continue;
        }
        let expected = !block.contains(r#"test:expectedResults "false""#);
        entries.push(Entry { id, expected });
    }
    entries
}

/// Applies the substitutions of the suite site to a template.
fn substitute(text: &str) -> String {
    let xhtml = Regex::new(r"([0-9]{4})\.xhtml").unwrap();
    xhtml.replace_all(text, "$1.html").replace("$TCPATH", TCPATH)
}

/// The HTML5 document of a test, as `get_test_content` of the suite site builds it.
///
/// The lines before `<head>` hold attributes of the root element. A JSON object among
/// them holds prefix mappings, which become a `prefix` attribute.
fn html_document(id: &str) -> String {
    let template = read_suite_file(&format!("tests/{id}.txt"));
    let mut found_head = false;
    let mut in_json = false;
    let mut json = String::new();
    let mut root_attributes: Vec<String> = Vec::new();
    let mut content = String::new();
    for line in template.split_inclusive('\n') {
        if line.contains("<head") {
            found_head = true;
        } else if line.contains('{') {
            in_json = true;
        }
        if found_head {
            content.push_str(line);
        } else if in_json {
            json.push_str(line.trim());
            if line.contains('}') {
                in_json = false;
            }
        } else {
            root_attributes.push(line.trim().to_owned());
        }
    }
    let pair = Regex::new(r#""([^"]+)"\s*:\s*"([^"]+)""#).unwrap();
    let prefixes: Vec<String> = pair
        .captures_iter(&json)
        .map(|c| format!("{}: {}", &c[1], &c[2]))
        .collect();
    let prefix_attribute = if prefixes.is_empty() {
        String::new()
    } else {
        format!(r#"prefix="{}""#, prefixes.join(" "))
    };
    let mut root = root_attributes.join("\n");
    if !root.is_empty() {
        root = format!(" {root}");
    }
    root = format!("{prefix_attribute}{root}");
    if !prefix_attribute.is_empty() {
        root = format!(" {root}");
    }
    format!("<!DOCTYPE html>\n<html{root}>\n{}</html>", substitute(&content))
}

fn run(id: &str) {
    let entry = manifest_entries()
        .into_iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("No manifest entry for {id}"));
    let html = html_document(id);
    let base = format!("{TCPATH}/{id}.html");
    let mut graph = RdfaParser::new(&base)
        .unwrap()
        .parse(&html)
        .unwrap_or_else(|e| panic!("{id}: {e}\n--- document\n{html}"));
    let query = substitute(&read_suite_file(&format!("tests/{id}.sparql")));
    graph.ensure_store().unwrap();
    let result = graph
        .query_ask(&query)
        .unwrap_or_else(|e| panic!("{id}: the ASK query fails: {e}"));
    if result != entry.expected {
        let mut ntriples = Vec::new();
        graph.serialize(&RDFFormat::NTriples, &mut ntriples).unwrap();
        panic!(
            "{id}: the ASK query gives {result}, the suite expects {}\n--- document\n{html}\n--- query\n{query}\n--- triples\n{}",
            entry.expected,
            String::from_utf8(ntriples).unwrap()
        );
    }
}

macro_rules! rdfa_tests {
    ($($id:ident),* $(,)?) => {
        const TESTED: &[&str] = &[$(stringify!($id)),*];
        $(
            #[test]
            fn $id() {
                run(&stringify!($id)[1..]);
            }
        )*
    };
}

#[cfg(test)]
mod test {
    use super::*;

    rdfa_tests!(
        t0001, t0006, t0007, t0008, t0009, t0010, t0014, t0015, t0017, t0018, t0020, t0021, t0023, t0025, t0026, t0027,
        t0029, t0030, t0031, t0032, t0033, t0034, t0036, t0038, t0048, t0049, t0050, t0051, t0052, t0053, t0054, t0055,
        t0056, t0057, t0059, t0060, t0063, t0064, t0065, t0066, t0067, t0068, t0069, t0070, t0071, t0072, t0073, t0074,
        t0075, t0080, t0083, t0084, t0088, t0089, t0091, t0093, t0099, t0104, t0106, t0107, t0110, t0111, t0112, t0115,
        t0117, t0118, t0119, t0120, t0122, t0126, t0134, t0140, t0174, t0175, t0176, t0177, t0178, t0181, t0182, t0186,
        t0187, t0188, t0189, t0190, t0196, t0197, t0206, t0207, t0213, t0214, t0216, t0217, t0218, t0219, t0220, t0221,
        t0224, t0225, t0228, t0229, t0231, t0232, t0233, t0246, t0247, t0248, t0249, t0250, t0251, t0252, t0253, t0254,
        t0255, t0257, t0259, t0261, t0262, t0263, t0264, t0265, t0266, t0267, t0268, t0269, t0271, t0272, t0273, t0274,
        t0275, t0276, t0277, t0278, t0279, t0281, t0282, t0283, t0284, t0285, t0287, t0289, t0290, t0291, t0292, t0293,
        t0296, t0297, t0298, t0299, t0300, t0301, t0302, t0311, t0312, t0315, t0316, t0317, t0318, t0321, t0322, t0323,
        t0324, t0325, t0326, t0327, t0328, t0329, t0330, t0331, t0332, t0333, t0334,
    );

    #[test]
    fn manifest_entries_are_all_tested() {
        let in_manifest: BTreeSet<String> = manifest_entries().into_iter().map(|e| format!("t{}", e.id)).collect();
        let tested: BTreeSet<String> = TESTED.iter().map(|s| s.to_string()).collect();
        assert_eq!(in_manifest, tested);
    }
}

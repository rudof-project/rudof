//! Checks that the SHACL files of `tests/suite` have the semantics of their ShEx files.
//!
//! The ShEx test suite says which nodes conform to its schemas. For the schemas in `tests/suite`,
//! this test validates the same nodes with the SHACL file, and expects the same results.

#[cfg(not(target_family = "wasm"))]
mod suite_manifest;

#[cfg(not(target_family = "wasm"))]
mod run {
    use crate::suite_manifest::{read_entries, read_file};
    use libtest_mimic::{Arguments, Failed, Trial};
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::ReaderMode;
    use serde_json::Value;
    use shacl::ir::{IRSchema, RecursionSemantics};
    use shacl::validator::processor::{GraphValidation, ShaclProcessor};
    use shacl::validator::store::Graph;
    use shacl::validator::{ShaclConfig, ShaclValidationMode};
    use sparql_service::RdfData;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    const VALIDATION: &str = "../shex_testsuite/shexTest/validation";
    const BASE: &str = "https://raw.githubusercontent.com/shexSpec/shexTest/master/validation/manifest";

    struct ValidationTest {
        name: String,
        shacl: PathBuf,
        shape: String,
        data: PathBuf,
        focus: String,
        conforms: bool,
    }

    fn read_tests() -> Vec<ValidationTest> {
        let shacl_files: HashMap<String, PathBuf> = read_entries()
            .into_iter()
            .filter_map(|entry| Some((format!("../schemas/{}.shex", entry.name), entry.shacl?)))
            .collect();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(VALIDATION);
        let manifest: Value = serde_json::from_str(&read_file(&folder.join("manifest.jsonld")))
            .expect("the manifest of the ShEx test suite should be valid");
        let entries = manifest["@graph"][0]["entries"].as_array().expect("entries");
        entries
            .iter()
            .filter_map(|entry| {
                let action = &entry["action"];
                let text = |key: &str| action[key].as_str().map(str::to_owned);
                Some(ValidationTest {
                    name: entry["name"].as_str()?.to_owned(),
                    shacl: shacl_files.get(action["schema"].as_str()?)?.clone(),
                    shape: text("shape")?,
                    data: folder.join(text("data")?),
                    // sh:targetNode cannot name a blank node of the data
                    focus: text("focus").filter(|focus| !focus.starts_with("_:"))?,
                    conforms: entry["@type"] == "sht:ValidationTest",
                })
            })
            .collect()
    }

    fn run_test(test: &ValidationTest) -> Result<(), Failed> {
        let shapes = format!(
            "{}\n<{}> <http://www.w3.org/ns/shacl#targetNode> <{}> .",
            read_file(&test.shacl),
            test.shape,
            test.focus
        );
        let schema = IRSchema::from_str(&shapes, &RDFFormat::Turtle, Some(BASE), &ReaderMode::Strict)?;
        let data = RdfData::from_str(
            &read_file(&test.data),
            &RDFFormat::Turtle,
            Some(BASE),
            // Some data has language tags that are not registered
            &ReaderMode::Lax,
        )?;
        // Recursive ShEx schemas have the greatest fixpoint semantics
        let config = ShaclConfig::default().with_recursion_semantics(RecursionSemantics::Gfp);
        let mut validation = GraphValidation::from(Graph::from(data));
        let report = validation.validate(&schema, &ShaclValidationMode::Native, &config)?;
        if report.conforms() == test.conforms {
            Ok(())
        } else {
            Err(format!("conforms is {}, but it should be {}", report.conforms(), test.conforms).into())
        }
    }

    pub fn main() {
        let tests = read_tests();
        assert!(!tests.is_empty(), "no validation tests for the schemas in tests/suite");
        let trials = tests
            .into_iter()
            .map(|test| Trial::test(test.name.clone(), move || run_test(&test)))
            .collect();
        libtest_mimic::run(&Arguments::from_args(), trials).exit();
    }
}

fn main() {
    #[cfg(not(target_family = "wasm"))]
    run::main();
}

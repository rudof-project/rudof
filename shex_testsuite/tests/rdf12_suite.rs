//! Runs the ShEx tests for RDF 1.2 (`shexTest-rdf12`).
//!
//! Each test compares the entries that fail with the baseline in `tests/rdf12/`.
//! To update the baselines, run the tests with `UPDATE_BASELINE=1`.

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use rudof_iri::IriS;
    use serde::de::DeserializeOwned;
    use serde_json::Value;
    use shex_ast::{ShExParser, ast::Schema};
    use shex_testsuite::{
        manifest::Manifest, manifest_mode::ManifestShExSyntaxMode,
        manifest_negative_structure::ManifestNegativeStructure, manifest_negative_syntax::ManifestNegativeSyntax,
        manifest_schemas::ManifestSchemas, manifest_validation::ManifestValidation,
    };
    use std::{
        collections::BTreeSet,
        env, fs,
        panic::{AssertUnwindSafe, catch_unwind},
        path::{Path, PathBuf},
    };

    fn suite(folder: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("shexTest-rdf12")
            .join(folder)
    }

    fn manifest<M: DeserializeOwned>(folder: &str) -> M {
        let text = fs::read_to_string(suite(folder).join("manifest.jsonld")).expect("read the manifest");
        serde_json::from_str(&text).expect("parse the manifest")
    }

    /// Runs `run` on each name, and compares the names that fail with a baseline.
    fn check_baseline(baseline: &str, names: &[String], run: impl Fn(&str) -> Result<(), String>) {
        assert!(!names.is_empty(), "the manifest has no entries");
        let mut failing = BTreeSet::new();
        for name in names {
            let error = match catch_unwind(AssertUnwindSafe(|| run(name))) {
                Ok(Ok(())) => continue,
                Ok(Err(e)) => e,
                Err(_) => "panic".to_owned(),
            };
            eprintln!("FAIL {name}: {error}");
            failing.insert(name.clone());
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rdf12").join(baseline);
        if env::var_os("UPDATE_BASELINE").is_some() {
            let text: String = failing.iter().map(|name| format!("{name}\n")).collect();
            fs::write(&path, text).expect("write the baseline");
            return;
        }
        let expected: BTreeSet<String> = fs::read_to_string(&path)
            .expect("read the baseline")
            .lines()
            .map(str::to_owned)
            .collect();
        let regressions: Vec<_> = failing.difference(&expected).collect();
        let improvements: Vec<_> = expected.difference(&failing).collect();
        assert!(
            regressions.is_empty() && improvements.is_empty(),
            "{baseline}: {} of {} entries fail.\nNew failures: {regressions:#?}\n\
             New passes (update the baseline with UPDATE_BASELINE=1): {improvements:#?}",
            failing.len(),
            names.len()
        );
    }

    /// The ShExC schema and the ShExJ schema are the same, and rudof writes ShExJ that it can read.
    #[test]
    fn schemas() {
        let manifest: ManifestSchemas = manifest("schemas");
        let base = suite("schemas");
        check_baseline("schemas_failing.txt", &manifest.entry_names(), |name| {
            manifest
                .run_entry(name, &base, ManifestShExSyntaxMode::ShExC)
                .map_err(|e| e.to_string())
        });
    }

    /// The ShExJ that rudof writes is equal to the ShExJ of the suite.
    /// A comparison of the parsed schemas cannot see a property that rudof ignores.
    #[test]
    fn schemas_as_json() {
        let manifest: ManifestSchemas = manifest("schemas");
        let base = suite("schemas");
        let read_json = |name: &str| -> Result<String, String> {
            fs::read_to_string(base.join(format!("{name}.json"))).map_err(|e| e.to_string())
        };
        check_baseline("schemas_as_json_failing.txt", &manifest.entry_names(), |name| {
            let json = read_json(name)?;
            let expected: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;

            let from_json = Schema::from_json_str(&json).map_err(|e| e.to_string())?;
            compare_json("ShExJ", &from_json, &expected)?;

            let shexc = fs::read_to_string(base.join(format!("{name}.shex"))).map_err(|e| e.to_string())?;
            let source = IriS::new_unchecked("");
            let from_shexc = ShExParser::parse(&shexc, None, &source)
                .map_err(|e| e.to_string())?
                .with_base(None)
                .with_prefixmap(None);
            compare_json("ShExC", &from_shexc, &expected)
        });
    }

    fn compare_json(format: &str, schema: &Schema, expected: &Value) -> Result<(), String> {
        let mut found = serde_json::to_value(schema).map_err(|e| e.to_string())?;
        // rudof writes `"abstract": false`, which is the default value.
        for shape in found["shapes"].as_array_mut().into_iter().flatten() {
            if let Some(shape) = shape.as_object_mut()
                && shape.get("abstract") == Some(&Value::Bool(false))
            {
                shape.remove("abstract");
            }
        }
        if found == *expected {
            Ok(())
        } else {
            Err(format!("from {format}\nexpected: {expected}\nfound:    {found}"))
        }
    }

    /// rudof writes ShExC that it can read.
    #[test]
    fn pretty_print() {
        let manifest: ManifestSchemas = manifest("schemas");
        let base = suite("schemas");
        check_baseline("pretty_print_failing.txt", &manifest.entry_names(), |name| {
            manifest
                .run_pretty_print_roundtrip_entry(name, &base)
                .map_err(|e| e.to_string())
        });
    }

    #[test]
    fn negative_syntax() {
        let manifest: ManifestNegativeSyntax = manifest("negativeSyntax");
        let base = suite("negativeSyntax");
        check_baseline("negative_syntax_failing.txt", &manifest.entry_names(), |name| {
            manifest
                .run_entry(name, &base, ManifestShExSyntaxMode::ShExC)
                .map_err(|e| e.to_string())
        });
    }

    #[test]
    fn negative_structure() {
        let manifest: ManifestNegativeStructure = manifest("negativeStructure");
        let base = suite("negativeStructure");
        check_baseline("negative_structure_failing.txt", &manifest.entry_names(), |name| {
            manifest
                .run_entry(name, &base, ManifestShExSyntaxMode::ShExC)
                .map_err(|e| e.to_string())
        });
    }

    fn validation(baseline: &str, syntax: ManifestShExSyntaxMode) {
        let manifest: ManifestValidation = manifest("validation");
        let base = suite("validation");
        check_baseline(baseline, &manifest.entry_names(), |name| {
            manifest.run_entry(name, &base, syntax).map_err(|e| e.to_string())
        });
    }

    #[test]
    fn validation_shexc() {
        validation("validation_shexc_failing.txt", ManifestShExSyntaxMode::ShExC);
    }

    #[test]
    fn validation_shexj() {
        validation("validation_shexj_failing.txt", ManifestShExSyntaxMode::ShExJ);
    }
}

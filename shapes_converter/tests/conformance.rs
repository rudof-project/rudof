//! Checks that the conversions between ShEx and SHACL keep the conformance of the data.
//!
//! - ShEx to SHACL: the schema becomes a shapes graph, and the shape map becomes targets.
//! - SHACL to ShEx: the shapes graph becomes a schema, and its targets become a shape map.
//!
//! In both directions, the same nodes must fail before and after the conversion. The tests come
//! from `tests/conformance/manifest.jsonld` and from the ShEx and SHACL test suites, which are git
//! submodules. From these test suites, it runs the tests that rudof can convert.
//!
//! You can run a given test by name:
//! ```sh
//! cargo test -p shapes_converter --test conformance -- shex-start-invalid
//! ```

#[cfg(not(target_family = "wasm"))]
mod run {
    use libtest_mimic::{Arguments, Failed, Trial};
    use rudof_iri::IriS;
    use rudof_rdf::rdf_core::{RDFFormat, Rdf};
    use rudof_rdf::rdf_impl::ReaderMode;
    use serde_json::Value;
    use shacl::ir::{IRSchema, RecursionSemantics};
    use shacl::validator::processor::{GraphValidation, ShaclProcessor};
    use shacl::validator::store::Graph;
    use shacl::validator::{ShaclConfig, ShaclValidationMode};
    use shapes_converter::{ShEx2Shacl, Shacl2ShEx, Shacl2ShExConfig, ShapeMap2Targets, Targets2ShapeMap};
    use shex_ast::ir::external_resolver::ExternalShapeResolverRegistry;
    use shex_ast::ir::schema_ir::SchemaIR;
    use shex_ast::ir::semantic_actions_registry::SemanticActionsRegistry;
    use shex_ast::shapemap::QueryShapeMap;
    use shex_ast::{ResolveMethod, Schema, ShExParser, ShapeMapParser};
    use shex_validation::{Validator, ValidatorConfig};
    use sparql_service::RdfData;
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    const SHEX_SUITE: &str = "../shex_testsuite/shexTest/validation";
    const SHACL_SUITE: &str = "../shacl/tests/data-shapes/data-shapes-test-suite/tests/core";

    /// Tests of the SHACL test suite where the results are different after the conversion to ShEx:
    /// - `sh:class` accepts the instances of the subclasses, and ShEx only the direct instances.
    /// - The results of a `sh:property` in a property shape name the value node, not the target.
    const KNOWN_DIFFERENCES: [&str; 3] = ["class-001", "class-003", "property-001"];

    /// Tests of the ShEx test suite where the results are different after the conversion to SHACL. In
    /// ShEx, the label of a blank node can satisfy a string facet. In SHACL, no blank node does.
    const SHEX_KNOWN_DIFFERENCES: [&str; 7] = [
        "1nonliteralLength_pass-bnode-equal",
        "1nonliteralMinlength_pass-bnode-equal",
        "1nonliteralMinlength_pass-bnode-long",
        "1nonliteralMaxlength_pass-bnode-equal",
        "1nonliteralMaxlength_pass-bnode-short",
        "1nonliteralPattern_pass-bnode-match",
        "1nonliteralPattern_pass-bnode-long",
    ];

    /// The nodes that do not conform to one of their shapes.
    type Failing = BTreeSet<String>;

    fn folder(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
    }

    fn read_file(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "Cannot read {}: {e}. Run `git submodule update --init --recursive`.",
                path.display()
            )
        })
    }

    fn read_data(path: &Path, base: &str) -> Result<RdfData, Failed> {
        let mut data = RdfData::from_str(&read_file(path), &RDFFormat::Turtle, Some(base), &ReaderMode::Lax)?;
        // The selectors of a shape map can be SPARQL queries
        data.check_store()?;
        Ok(data)
    }

    fn validate_shex(schema: &Schema, shapemap: &QueryShapeMap, data: &RdfData) -> Result<Failing, Failed> {
        let base = Some(IriS::new_unchecked("http://base.example/"));
        let mut compiled = SchemaIR::new(SemanticActionsRegistry::default());
        compiled.populate_from_schema_json(
            schema,
            &ExternalShapeResolverRegistry::default(),
            &ResolveMethod::default(),
            &base,
        )?;
        let validator = Validator::new(&compiled, &ValidatorConfig::default())?;
        let result = validator.validate_shapemap(shapemap, data, &compiled, &None)?;
        // The result also has the nodes that the validation visited from the ones in the shape map
        let mut failing = Failing::new();
        for (node, label) in shapemap.node_shapes(data)? {
            let node = RdfData::term_as_object(&node)?;
            let idx = compiled.find_ref(label)?;
            let label = compiled.shape_label_from_idx(&idx).ok_or("a shape without label")?;
            let status = result
                .get_info(&node.clone().into(), label)
                .ok_or_else(|| format!("no result for {node}@{label}"))?;
            if !status.is_conformant() {
                failing.insert(node.to_string());
            }
        }
        Ok(failing)
    }

    fn validate_shacl(schema: &IRSchema, data: &RdfData) -> Result<Failing, Failed> {
        // Recursive ShEx schemas have the greatest fixpoint semantics
        let config = ShaclConfig::default().with_recursion_semantics(RecursionSemantics::Gfp);
        let mut validation = GraphValidation::from(Graph::from(data.clone()));
        let report = validation.validate(schema, &ShaclValidationMode::Native, &config)?;
        Ok(report.results().iter().map(|r| r.focus_node().to_string()).collect())
    }

    /// `None` if the conversion does not support a feature of the schema.
    fn shex_to_shacl(schema: &Schema, shapemap: &QueryShapeMap) -> Result<Option<IRSchema>, Failed> {
        let Ok(mut shapes) = ShEx2Shacl::new().convert(schema) else {
            return Ok(None);
        };
        ShapeMap2Targets::new().add_targets(&mut shapes, shapemap, schema)?;
        Ok(Some(shapes))
    }

    fn shacl_to_shex(shapes: &IRSchema) -> Result<Option<(Schema, QueryShapeMap)>, Failed> {
        let mut converter = Shacl2ShEx::new(&Shacl2ShExConfig::default());
        if converter.convert(shapes).is_err() {
            return Ok(None);
        }
        let shapemap = Targets2ShapeMap::new().convert(shapes)?;
        Ok(Some((converter.current_shex().clone(), shapemap)))
    }

    fn check(step: &str, actual: &Failing, expected: &Failing) -> Result<(), Failed> {
        if actual == expected {
            Ok(())
        } else {
            Err(format!("{step}: the nodes that fail are {actual:?}, expected {expected:?}").into())
        }
    }

    fn unsupported() -> Failed {
        "the schema should be convertible".into()
    }

    fn run_entry(entry: &Value) -> Result<(), Failed> {
        let folder = folder("tests/conformance");
        let path = |key: &str| folder.join(entry[key].as_str().unwrap_or_else(|| panic!("no {key} in {entry}")));
        let data = read_data(&path("data"), "http://example.org/")?;
        let expected: Failing = entry["nonConformant"]
            .as_array()
            .ok_or("nonConformant is not a list")?
            .iter()
            .filter_map(|node| node.as_str().map(str::to_owned))
            .collect();
        match entry["@type"].as_str() {
            Some("ShExToShacl") => {
                let source = IriS::new_unchecked("http://example.org/");
                let schema = ShExParser::parse(&read_file(&path("schema")), None, &source)?;
                let prefixmap = schema.prefixmap();
                let shapemap =
                    ShapeMapParser::parse(&read_file(&path("shapemap")), &prefixmap, &None, &prefixmap, &None)?;
                check("ShEx", &validate_shex(&schema, &shapemap, &data)?, &expected)?;
                let shapes = shex_to_shacl(&schema, &shapemap)?.ok_or_else(unsupported)?;
                check("Converted to SHACL", &validate_shacl(&shapes, &data)?, &expected)?;
                let (schema, shapemap) = shacl_to_shex(&shapes)?.ok_or_else(unsupported)?;
                check(
                    "Converted back to ShEx",
                    &validate_shex(&schema, &shapemap, &data)?,
                    &expected,
                )
            },
            Some("ShaclToShEx") => {
                let shapes = IRSchema::from_str(
                    &read_file(&path("schema")),
                    &RDFFormat::Turtle,
                    None,
                    &ReaderMode::Strict,
                )?;
                check("SHACL", &validate_shacl(&shapes, &data)?, &expected)?;
                let (schema, shapemap) = shacl_to_shex(&shapes)?.ok_or_else(unsupported)?;
                check(
                    "Converted to ShEx",
                    &validate_shex(&schema, &shapemap, &data)?,
                    &expected,
                )?;
                let shapes = shex_to_shacl(&schema, &shapemap)?.ok_or_else(unsupported)?;
                check("Converted back to SHACL", &validate_shacl(&shapes, &data)?, &expected)
            },
            other => Err(format!("unknown test type {other:?}").into()),
        }
    }

    fn manifest_tests() -> Vec<Trial> {
        let manifest: Value = serde_json::from_str(&read_file(&folder("tests/conformance/manifest.jsonld")))
            .expect("manifest.jsonld should be valid");
        let entries = manifest["@graph"][0]["entries"].as_array().expect("entries").clone();
        entries
            .into_iter()
            .map(|entry| {
                let name = entry["name"].as_str().expect("name").to_owned();
                Trial::test(name, move || run_entry(&entry))
            })
            .collect()
    }

    /// The validation tests of the ShEx test suite whose schemas rudof can convert to SHACL.
    fn shex_suite_tests() -> Vec<Trial> {
        const BASE: &str = "https://raw.githubusercontent.com/shexSpec/shexTest/master/validation/manifest";
        let folder = folder(SHEX_SUITE);
        let manifest: Value = serde_json::from_str(&read_file(&folder.join("manifest.jsonld")))
            .expect("the manifest of the ShEx test suite should be valid");
        let entries = manifest["@graph"][0]["entries"].as_array().expect("entries");
        let base = Some(IriS::new_unchecked(BASE));
        entries
            .iter()
            .filter_map(|entry| {
                let action = &entry["action"];
                let source = read_file(&folder.join(action["schema"].as_str()?));
                let schema = ShExParser::parse(&source, base.clone(), base.as_ref()?).ok()?;
                // A target cannot name a blank node of the data
                let focus = action["focus"].as_str().filter(|focus| !focus.starts_with("_:"))?;
                let shape = action["shape"]
                    .as_str()
                    .map_or("START".to_owned(), |s| format!("<{s}>"));
                let shapemap = ShapeMapParser::parse(&format!("<{focus}>@{shape}"), &None, &base, &None, &base).ok()?;
                // Compared with the declared result, not with the one of rudof
                let expected = entry["@type"] == "sht:ValidationTest";
                let shapes = shex_to_shacl(&schema, &shapemap).transpose()?;
                let data = folder.join(action["data"].as_str()?);
                let known_difference = SHEX_KNOWN_DIFFERENCES.contains(&entry["name"].as_str()?);
                Some(Trial::test(
                    format!("shexTest-{}", entry["name"].as_str()?),
                    move || {
                        let failing = validate_shacl(&shapes?, &read_data(&data, BASE)?)?;
                        match (failing.is_empty() == expected, known_difference) {
                            (true, false) | (false, true) => Ok(()),
                            (true, true) => Err("it works now, remove it from SHEX_KNOWN_DIFFERENCES".into()),
                            (false, false) => Err(format!(
                                "conforms should be {expected}, the nodes that fail are {failing:?}"
                            )
                            .into()),
                        }
                    },
                ))
            })
            .collect()
    }

    /// The Core tests of the SHACL test suite whose shapes graphs rudof can convert to ShEx.
    fn shacl_suite_tests() -> Vec<Trial> {
        let mut files: Vec<PathBuf> = fs::read_dir(folder(SHACL_SUITE))
            .expect("the SHACL test suite is a git submodule")
            .filter_map(|entry| fs::read_dir(entry.ok()?.path()).ok())
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.extension().is_some_and(|e| e == "ttl"))
            .collect();
        files.sort();
        files
            .into_iter()
            .filter_map(|path| {
                let source = read_file(&path);
                // The data and the shapes are in the same file
                if !source.contains("sht:dataGraph <>") || !source.contains("sht:shapesGraph <>") {
                    return None;
                }
                let base = "http://example.org/test";
                let shapes = IRSchema::from_str(&source, &RDFFormat::Turtle, Some(base), &ReaderMode::Lax).ok()?;
                let converted = shacl_to_shex(&shapes).transpose()?;
                let name = path.file_stem()?.to_string_lossy().into_owned();
                let known_difference = KNOWN_DIFFERENCES.contains(&name.as_str());
                Some(Trial::test(format!("data-shapes-{name}"), move || {
                    let data = read_data(&path, base)?;
                    let (schema, shapemap) = converted?;
                    let expected = validate_shacl(&shapes, &data)?;
                    let failing = validate_shex(&schema, &shapemap, &data)?;
                    match (check("Converted to ShEx", &failing, &expected), known_difference) {
                        (Ok(()), true) => Err("it works now, remove it from KNOWN_DIFFERENCES".into()),
                        (Err(_), true) => Ok(()),
                        (result, false) => result,
                    }
                }))
            })
            .collect()
    }

    pub fn main() {
        let mut trials = manifest_tests();
        for (suite, tests) in [("ShEx", shex_suite_tests()), ("SHACL", shacl_suite_tests())] {
            assert!(!tests.is_empty(), "no test of the {suite} test suite can be converted");
            trials.extend(tests);
        }
        libtest_mimic::run(&Arguments::from_args(), trials).exit();
    }
}

fn main() {
    #[cfg(not(target_family = "wasm"))]
    run::main();
}

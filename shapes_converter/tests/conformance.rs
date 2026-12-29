//! Checks that the conversions between ShEx and SHACL keep the conformance of the data.
//!
//! - ShEx to SHACL: the schema becomes a shapes graph, and the shape map becomes targets.
//! - SHACL to ShEx: the shapes graph becomes a schema, and its targets become a shape map.
//! - ShEx to SHACL only: a shapes graph with node expressions has no conversion to ShEx. The test
//!   also checks a shapes graph written by hand.
//! - ShEx to CoShaMo: the schema becomes a CoShaMo document, and then a schema again.
//!
//! In both directions, the same nodes must fail before and after the conversion. The tests come
//! from `tests/conformance/manifest.jsonld` and from the ShEx and SHACL test suites, which are git
//! submodules. From the ShEx test suite, it runs only the tests that rudof can convert. From the SHACL
//! test suite, it runs all the Core tests, with a list of the ones that rudof cannot convert.
//!
//! You can run a given test by name:
//! ```sh
//! cargo test -p shapes_converter --test conformance -- shex-start-invalid
//! ```

#[cfg(not(target_family = "wasm"))]
mod run {
    use coshamo::{CoShaMo, CoShaMoError, ConversionOptions, ShEx2CoShaMo, Shacl2CoShaMo, coshamo2shacl, coshamo2shex};
    use libtest_mimic::{Arguments, Failed, Trial};
    use rudof_iri::IriS;
    use rudof_rdf::rdf_core::term::{Object, Triple};
    use rudof_rdf::rdf_core::{NeighsRDF, RDFFormat, Rdf};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use serde_json::Value;
    use shacl::ir::{IRSchema, RecursionSemantics};
    use shacl::rdf::ShaclWriter;
    use shacl::validator::processor::{GraphValidation, ShaclProcessor};
    use shacl::validator::store::Graph;
    use shacl::validator::{ShaclConfig, ShaclValidationMode};
    use shapes_converter::{ShapeMap2Targets, Targets2ShapeMap};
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

    /// Tests of the SHACL test suite where ShEx rejects more nodes. `sh:class` accepts the instances of
    /// the subclasses, and ShEx only the direct instances.
    const SUBCLASS_DIFFERENCES: [&str; 3] = ["node/class-001", "node/class-003", "property/class-001"];

    /// Tests of the SHACL test suite with a `sh:property` in a property shape. The results of SHACL name
    /// the value node that fails, and the ones of ShEx and CoShaMo name the target.
    const NESTED_PROPERTIES: [&str; 2] = ["property/property-001", "validation-reports/shared"];

    /// Tests of the SHACL test suite that rudof cannot convert to CoShaMo, with a part of the error.
    const NOT_IN_COSHAMO: [(&str, &str); 2] = [
        ("node/disjoint-001", "sh:disjoint in a node shape"),
        ("node/equals-001", "sh:equals in a node shape"),
    ];

    /// Tests of the SHACL test suite that rudof cannot convert to ShEx, with a part of the error.
    const NOT_CONVERTIBLE: [(&str, &str); 22] = [
        ("complex/shacl-shacl", "the property path"),
        ("node/disjoint-001", "sh:disjoint in a node shape"),
        ("node/equals-001", "sh:equals in a node shape"),
        ("node/minInclusive-002", "facets that are not numbers"),
        ("node/minInclusive-003", "facets that are not numbers"),
        ("path/path-alternative-001", "the property path"),
        ("path/path-complex-001", "the property path"),
        ("path/path-complex-002", "the property path"),
        ("path/path-oneOrMore-001", "the property path"),
        ("path/path-sequence-001", "the property path"),
        ("path/path-sequence-002", "the property path"),
        ("path/path-sequence-duplicate-001", "the property path"),
        ("path/path-strange-001", "the property path"),
        ("path/path-strange-002", "the property path"),
        ("path/path-zeroOrMore-001", "the property path"),
        ("path/path-zeroOrOne-001", "the property path"),
        ("property/disjoint-001", "the constraint disjoint"),
        ("property/equals-001", "the constraint equals"),
        ("property/lessThan-001", "the constraint lessThan"),
        ("property/lessThan-002", "the constraint lessThan"),
        ("property/lessThanOrEquals-001", "the constraint lessThanOrEquals"),
        ("property/uniqueLang-001", "the constraint uniqueLang"),
    ];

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

    fn options() -> ConversionOptions {
        ConversionOptions::new().with_conformance_only(true)
    }

    fn convert_shacl(shapes: &IRSchema) -> Result<Schema, CoShaMoError> {
        coshamo2shex(&Shacl2CoShaMo::new(options()).convert(shapes)?)
    }

    /// `None` if the conversion does not support a feature of the schema.
    fn shex_to_shacl(schema: &Schema, shapemap: &QueryShapeMap) -> Result<Option<IRSchema>, Failed> {
        let coshamo = ShEx2CoShaMo::new(options()).convert(schema);
        let Ok(mut shapes) = coshamo.and_then(|coshamo| coshamo2shacl(&coshamo)) else {
            return Ok(None);
        };
        ShapeMap2Targets::new().add_targets(&mut shapes, shapemap, schema)?;
        Ok(Some(shapes))
    }

    fn shacl_to_shex(shapes: &IRSchema) -> Result<Option<(Schema, QueryShapeMap)>, Failed> {
        let Ok(schema) = convert_shacl(shapes) else {
            return Ok(None);
        };
        let shapemap = Targets2ShapeMap::new().convert(shapes)?;
        Ok(Some((schema, shapemap)))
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
            // rudof cannot convert the shapes graph back to ShEx
            Some("ShExToShaclOnly") => {
                let source = IriS::new_unchecked("http://example.org/");
                let schema = ShExParser::parse(&read_file(&path("schema")), None, &source)?;
                let shapemap = ShapeMapParser::parse(&read_file(&path("shapemap")), &None, &None, &None, &None)?;
                check("ShEx", &validate_shex(&schema, &shapemap, &data)?, &expected)?;
                let coshamo = ShEx2CoShaMo::new(options()).convert(&schema)?;
                let again = coshamo2shex(&CoShaMo::from_yaml(&coshamo.to_yaml())?)?;
                check(
                    "Converted to CoShaMo and back",
                    &validate_shex(&again, &shapemap, &data)?,
                    &expected,
                )?;
                // The shapes graph has the same meaning after rudof writes it
                let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
                writer.register(&coshamo2shacl(&coshamo)?)?;
                let mut turtle = Vec::new();
                writer.serialize(&RDFFormat::Turtle, &mut turtle)?;
                let turtle = String::from_utf8(turtle)?;
                for (step, shapes) in [("SHACL", read_file(&path("shacl"))), ("Converted to SHACL", turtle)] {
                    let mut shapes = IRSchema::from_str(&shapes, &RDFFormat::Turtle, None, &ReaderMode::Strict)?;
                    ShapeMap2Targets::new().add_targets(&mut shapes, &shapemap, &schema)?;
                    let failing = validate_shacl(&shapes, &data).map_err(|e| format!("{step}: {e:?}"))?;
                    check(step, &failing, &expected)?;
                }
                Ok(())
            },
            // SHACL cannot represent the schema
            Some("ShExToCoShaMo") => {
                let source = IriS::new_unchecked("http://example.org/");
                let schema = ShExParser::parse(&read_file(&path("schema")), None, &source)?;
                let shapemap = ShapeMapParser::parse(&read_file(&path("shapemap")), &None, &None, &None, &None)?;
                check("ShEx", &validate_shex(&schema, &shapemap, &data)?, &expected)?;
                let coshamo = ShEx2CoShaMo::new(options()).convert(&schema)?;
                let coshamo = CoShaMo::from_yaml(&coshamo.to_yaml())?;
                let schema = coshamo2shex(&coshamo)?;
                check(
                    "Converted to CoShaMo and back",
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

    /// A validation test of the SHACL test suite.
    struct ShaclSuiteTest {
        shapes: IRSchema,
        data: RdfData,
        /// The focus nodes of the declared validation report.
        expected: Failing,
    }

    /// Reads a test. Its shapes graph and its data graph can be in other files.
    fn read_shacl_suite_test(path: &Path) -> Result<ShaclSuiteTest, Failed> {
        const BASE: &str = "http://example.org/test/";
        let folder = path.parent().ok_or("the test has no folder")?;
        let name = path.file_name().ok_or("the test has no name")?.to_string_lossy();
        let test = read_data(path, &format!("{BASE}{name}"))?;
        let objects = |predicate: String| -> Result<Vec<Object>, Failed> {
            let predicate = IriS::new_unchecked(&predicate).into();
            test.triples_with_predicate(&predicate)?
                .map(|triple| Ok(RdfData::term_as_object(&triple.into_object())?))
                .collect()
        };
        let graph = |predicate: &str| -> Result<(PathBuf, String), Failed> {
            let graphs = objects(format!("http://www.w3.org/ns/shacl-test#{predicate}"))?;
            let [Object::Iri(graph)] = graphs.as_slice() else {
                return Err(format!("expected one {predicate}, found {graphs:?}").into());
            };
            let file = graph
                .as_str()
                .strip_prefix(BASE)
                .ok_or("the graph is not a local file")?;
            Ok((folder.join(file), graph.as_str().to_owned()))
        };
        let (shapes, shapes_base) = graph("shapesGraph")?;
        let (data, data_base) = graph("dataGraph")?;
        Ok(ShaclSuiteTest {
            shapes: IRSchema::from_str(
                &read_file(&shapes),
                &RDFFormat::Turtle,
                Some(&shapes_base),
                &ReaderMode::Lax,
            )?,
            data: read_data(&data, &data_base)?,
            expected: objects("http://www.w3.org/ns/shacl#focusNode".to_owned())?
                .iter()
                .map(ToString::to_string)
                .collect(),
        })
    }

    /// Converts the shapes to a CoShaMo document and back. The model has more features than ShEx.
    fn check_coshamo(name: &str, shapes: &IRSchema, data: &RdfData, expected: &Failing) -> Result<(), Failed> {
        let reason = NOT_IN_COSHAMO.iter().find(|(test, _)| *test == name).map(|(_, r)| *r);
        let coshamo = match (Shacl2CoShaMo::new(options()).convert(shapes), reason) {
            (Ok(coshamo), None) => coshamo,
            (Ok(_), Some(_)) => return Err("the model has it now, remove it from NOT_IN_COSHAMO".into()),
            (Err(error), Some(reason)) if error.to_string().contains(reason) => return Ok(()),
            (Err(error), _) => return Err(error.into()),
        };
        let coshamo = CoShaMo::from_yaml(&coshamo.to_yaml())?;
        // The model only has the targets that are classes
        let shapemap = Targets2ShapeMap::new().convert(shapes)?;
        let mut converted = coshamo2shacl(&coshamo)?;
        ShapeMap2Targets::new().add_targets(&mut converted, &shapemap, &Schema::default())?;
        let failing = validate_shacl(&converted, data)?;
        if NESTED_PROPERTIES.contains(&name) && failing.is_empty() == expected.is_empty() {
            return Ok(());
        }
        check("Converted to CoShaMo and back", &failing, expected)
    }

    fn run_shacl_suite_test(name: &str, path: &Path) -> Result<(), Failed> {
        let ShaclSuiteTest { shapes, data, expected } = read_shacl_suite_test(path)?;
        check("SHACL", &validate_shacl(&shapes, &data)?, &expected)?;
        check_coshamo(name, &shapes, &data, &expected)?;

        let converted = convert_shacl(&shapes).map_err(|e| e.to_string());
        let reason = NOT_CONVERTIBLE.iter().find(|(test, _)| *test == name).map(|(_, r)| *r);
        let schema = match (converted, reason) {
            (Ok(schema), None) => schema,
            (Ok(_), Some(_)) => return Err("it is convertible now, remove it from NOT_CONVERTIBLE".into()),
            (Err(error), Some(reason)) if error.contains(reason) => return Ok(()),
            (Err(error), _) => return Err(error.into()),
        };

        let shapemap = Targets2ShapeMap::new().convert(&shapes)?;
        let failing = validate_shex(&schema, &shapemap, &data)?;
        let same = failing == expected;
        let expected_back = if SUBCLASS_DIFFERENCES.contains(&name) {
            if same || !failing.is_superset(&expected) {
                return Err(
                    format!("the nodes that fail in ShEx are {failing:?}, expected more than {expected:?}").into(),
                );
            }
            &expected
        } else if NESTED_PROPERTIES.contains(&name) {
            if same || failing.is_empty() != expected.is_empty() {
                return Err(
                    format!("the nodes that fail in ShEx are {failing:?}, expected other than {expected:?}").into(),
                );
            }
            &failing
        } else {
            check("Converted to ShEx", &failing, &expected)?;
            &expected
        };

        let shapes = shex_to_shacl(&schema, &shapemap)?.ok_or_else(unsupported)?;
        check(
            "Converted back to SHACL",
            &validate_shacl(&shapes, &data)?,
            expected_back,
        )
    }

    /// The Core tests of the SHACL test suite. All of them run, also if rudof cannot convert them.
    fn shacl_suite_tests() -> Vec<Trial> {
        let mut files: Vec<PathBuf> = fs::read_dir(folder(SHACL_SUITE))
            .expect("the SHACL test suite is a git submodule")
            .filter_map(|entry| fs::read_dir(entry.ok()?.path()).ok())
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.extension().is_some_and(|e| e == "ttl"))
            .filter(|path| read_file(path).contains("sht:dataGraph"))
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|path| {
                // The names are unique in a folder only
                let file = path.with_extension("");
                let folder = path.parent().and_then(Path::file_name).unwrap_or_default();
                let name = Path::new(folder)
                    .join(file.file_name().unwrap_or_default())
                    .display()
                    .to_string()
                    .replace('\\', "/");
                Trial::test(format!("data-shapes-{name}"), move || {
                    run_shacl_suite_test(&name, &path)
                })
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

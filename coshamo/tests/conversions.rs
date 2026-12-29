//! Runs every test of `tests/suite/manifest.jsonld`: the ShEx, CoShaMo and SHACL files of a test
//! convert to each other.
//!
//! You can run a given test by name:
//! ```sh
//! cargo test -p coshamo --test conversions -- 1dotRef1
//! ```

#[cfg(not(target_family = "wasm"))]
mod suite_manifest;

#[cfg(not(target_family = "wasm"))]
mod run {
    use crate::suite_manifest::{Entry, read_entries, read_file};
    use coshamo::{CoShaMo, ShEx2CoShaMo, Shacl2CoShaMo, coshamo2shacl, coshamo2shex};
    use libtest_mimic::{Arguments, Failed, Trial};
    use rudof_iri::IriS;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use shacl::ir::IRSchema;
    use shacl::rdf::ShaclWriter;
    use shex_ast::{Schema, ShExFormatter, ShExParser};

    fn read_shacl(turtle: &str) -> Result<CoShaMo, Failed> {
        let schema = IRSchema::from_str(turtle, &RDFFormat::Turtle, None, &ReaderMode::Strict)?;
        Ok(Shacl2CoShaMo::default().convert(&schema)?)
    }

    fn write_shacl(coshamo: &CoShaMo) -> Result<String, Failed> {
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(&coshamo2shacl(coshamo)?)?;
        let mut turtle = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut turtle)?;
        Ok(String::from_utf8(turtle)?)
    }

    fn check(step: &str, actual: &CoShaMo, expected: &CoShaMo) -> Result<(), Failed> {
        if actual.shapes() == expected.shapes() && actual.start() == expected.start() {
            Ok(())
        } else {
            Err(format!(
                "{step}\nexpected:\n{}\nactual:\n{}",
                expected.to_yaml(),
                actual.to_yaml()
            )
            .into())
        }
    }

    /// Every model that DCTAP can represent is the same after a conversion to CSV and back.
    #[cfg(feature = "dctap")]
    fn check_dctap(coshamo: &CoShaMo) -> Result<(), Failed> {
        if !coshamo.dctap_obstacles().is_empty() {
            return Ok(());
        }
        let config = dctap::TapConfig::default();
        let mut csv = Vec::new();
        coshamo::coshamo2dctap(coshamo)?.write_csv(&mut csv, &config)?;
        let tap = dctap::DCTap::from_reader(&csv[..], &config)?;
        let converter = coshamo::Dctap2CoShaMo::default().with_prefixmap(coshamo.prefixmap().clone());
        let mut expected = CoShaMo::new();
        for (label, shape) in coshamo.shapes() {
            // A profile has no targets
            expected.add_shape(label.clone(), shape.clone().with_target_classes([]))?;
        }
        check("DCTAP round trip", &converter.convert(&tap)?, &expected)
    }

    #[cfg(not(feature = "dctap"))]
    fn check_dctap(_: &CoShaMo) -> Result<(), Failed> {
        Ok(())
    }

    /// Every model that rdf-config can represent is the same after a conversion to its YAML and back.
    #[cfg(feature = "rdf-config")]
    fn check_rdf_config(coshamo: &CoShaMo) -> Result<(), Failed> {
        if !coshamo.rdf_config_obstacles().is_empty() {
            return Ok(());
        }
        let read = |config: &rdf_config::RdfConfigModel| {
            let documents = config.to_documents()?;
            let config = rdf_config::RdfConfigModel::from_reader(documents.as_bytes(), String::new())?;
            let base = Some(IriS::new_unchecked("http://a.example/"));
            let converter = coshamo::RdfConfig2CoShaMo::default().with_base(base);
            Ok::<_, Failed>(converter.convert(&config)?)
        };
        let config = coshamo::coshamo2rdf_config(coshamo)?;
        let again = read(&config)?;
        let written = coshamo::coshamo2rdf_config(&again)?;
        check("Second rdf-config round trip", &read(&written)?, &again)?;
        // A subject has a CamelCase name, and its classes are also a constraint
        let has_targets = coshamo
            .shapes()
            .values()
            .any(|shape| !shape.target_classes().is_empty());
        // Only ShEx has a start shape
        if has_targets || coshamo.start().is_some() || !coshamo.shapes().keys().eq(again.shapes().keys()) {
            return Ok(());
        }
        let mut found = CoShaMo::new();
        for (label, shape) in again.shapes() {
            found.add_shape(label.clone(), shape.clone().with_target_classes([]))?;
        }
        check("rdf-config round trip", &found, coshamo)
    }

    #[cfg(not(feature = "rdf-config"))]
    fn check_rdf_config(_: &CoShaMo) -> Result<(), Failed> {
        Ok(())
    }

    fn run_entry(entry: &Entry) -> Result<(), Failed> {
        let expected = CoShaMo::from_yaml(&read_file(&entry.coshamo))?;
        check("YAML round trip", &CoShaMo::from_yaml(&expected.to_yaml())?, &expected)?;

        let source = IriS::new_unchecked("http://a.example/schema");
        let shex = ShExParser::parse(&read_file(&entry.shex), None, &source)?;
        check("ShEx to CoShaMo", &ShEx2CoShaMo::default().convert(&shex)?, &expected)?;

        let shex = Schema::from_json_str(&coshamo2shex(&expected)?.to_string())?;
        check("CoShaMo to ShEx", &ShEx2CoShaMo::default().convert(&shex)?, &expected)?;
        let shexc = ShExFormatter::default().without_colors().format_schema(&shex);
        let shex = ShExParser::parse(&shexc, None, &source).map_err(|e| format!("{e}\n{shexc}"))?;
        check("CoShaMo to ShExC", &ShEx2CoShaMo::default().convert(&shex)?, &expected)?;

        check_dctap(&expected)?;
        check_rdf_config(&expected)?;

        let obstacles = expected.shacl_obstacles();
        let Some(shacl) = &entry.shacl else {
            let obstacle = entry.obstacle.as_ref().ok_or("no shacl and no obstacle")?;
            let found = obstacles.iter().any(|o| o.reason.contains(obstacle));
            return found
                .then_some(())
                .ok_or_else(|| format!("obstacles: {obstacles:?}").into());
        };
        if !obstacles.is_empty() {
            return Err(format!("obstacles: {obstacles:?}").into());
        }
        if let Some(obstacle) = &entry.from_shacl_obstacle {
            for turtle in [read_file(shacl), write_shacl(&expected)?] {
                match read_shacl(&turtle) {
                    Err(error) if error.message().is_some_and(|m| m.contains(obstacle)) => {},
                    result => return Err(format!("{result:?} should have {obstacle}\n{turtle}").into()),
                }
            }
            return Ok(());
        }
        let expected = match &entry.coshamo_from_shacl {
            Some(file) => {
                let from_shacl = CoShaMo::from_yaml(&read_file(file))?;
                check(
                    "Model from SHACL to SHACL",
                    &read_shacl(&write_shacl(&from_shacl)?)?,
                    &from_shacl,
                )?;
                check("CoShaMo to SHACL", &read_shacl(&write_shacl(&expected)?)?, &from_shacl)?;
                from_shacl
            },
            None => expected,
        };
        check("SHACL to CoShaMo", &read_shacl(&read_file(shacl))?, &expected)?;
        check("CoShaMo to SHACL", &read_shacl(&write_shacl(&expected)?)?, &expected)
    }

    pub fn main() {
        let trials = read_entries()
            .into_iter()
            .map(|entry| Trial::test(entry.name.clone(), move || run_entry(&entry)))
            .collect();
        libtest_mimic::run(&Arguments::from_args(), trials).exit();
    }
}

fn main() {
    #[cfg(not(target_family = "wasm"))]
    run::main();
}

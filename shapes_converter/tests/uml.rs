//! Runs every test of `tests/uml/manifest.jsonld`: a CoShaMo model and its UML diagram convert to
//! each other. It also draws and reads back every model of the test suite of `coshamo`.
//!
//! You can run a given test by name:
//! ```sh
//! cargo test -p shapes_converter --test uml -- people
//! ```

#[cfg(not(target_family = "wasm"))]
mod run {
    use coshamo::{CoShaMo, ConversionOptions, ShEx2CoShaMo};
    use libtest_mimic::{Arguments, Failed, Trial};
    use rudof_iri::IriS;
    use rudof_viz::{BoxId, ConnectorKind, Diagram, DiagramScope, Shape, VizConfig, plain_text, read_plantuml};
    use serde_json::Value;
    use shapes_converter::{CoShaMo2Uml, ShEx2UmlConfig, Uml2CoShaMo};
    use shex_ast::ShExParser;
    use std::collections::HashSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn folder(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
    }

    fn read_file(path: &Path) -> Result<String, Failed> {
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()).into())
    }

    fn check(step: &str, actual: &CoShaMo, expected: &CoShaMo) -> Result<(), Failed> {
        if actual.shapes() == expected.shapes() && actual.start() == expected.start() {
            return Ok(());
        }
        let (expected, actual) = (expected.to_yaml(), actual.to_yaml());
        Err(format!("{step}\nexpected:\n{expected}\nactual:\n{actual}").into())
    }

    fn draw(coshamo: &CoShaMo, collapse: bool) -> Result<String, Failed> {
        let config = ShEx2UmlConfig::default().with_collapse_expressions(collapse);
        let mut converter = CoShaMo2Uml::new(&config);
        converter.convert(coshamo)?;
        let mut plantuml = Vec::new();
        converter.as_plantuml(&mut plantuml, &DiagramScope::all(), &VizConfig::default())?;
        Ok(String::from_utf8(plantuml)?)
    }

    /// The text of a box and of everything that it links to. A box with a title is only its title
    /// if another one links to it.
    fn describe(diagram: &Diagram, id: BoxId, is_target: bool, visited: &mut HashSet<BoxId>) -> String {
        let Some(b) = diagram.get_box(id) else {
            return format!("no box {id}");
        };
        let title = plain_text(b.title());
        if is_target && b.shape() == Shape::Class || !visited.insert(id) {
            return title;
        }
        let sections = b.compartments().iter().map(|section| {
            let lines: Vec<_> = section.lines().map(|line| words(&plain_text(line))).collect();
            lines.join("; ")
        });
        let sections: Vec<_> = sections.collect();
        let links: Vec<_> = diagram
            .connectors()
            .filter(|c| c.source() == id)
            .map(|c| {
                let arrow = match c.kind() {
                    ConnectorKind::Association => "-->",
                    ConnectorKind::Generalization => "-|>",
                    ConnectorKind::Line => "--",
                };
                let label = words(&plain_text(c.label().unwrap_or_default()));
                let decoration = c.target_decoration().unwrap_or_default().trim().to_owned();
                let target = describe(diagram, c.target(), true, visited);
                format!("{arrow}{decoration} {label} ({target})")
            })
            .collect();
        let kind = match b.shape() {
            Shape::Class => b.stereotype().filter(|s| *s == "undefined").unwrap_or("class"),
            Shape::Untitled => "untitled",
            _ => "node",
        };
        format!("{kind} '{title}' [{}] {}", sections.join(" / "), links.join(", "))
    }

    /// The parentheses are not part of the comparison.
    fn words(text: &str) -> String {
        let words: Vec<_> = text
            .split_whitespace()
            .map(|word| word.trim_matches(['(', ')']))
            .collect();
        words.join(" ")
    }

    fn describe_all(diagram: &Diagram) -> Vec<String> {
        let targets: HashSet<_> = diagram.connectors().map(|c| c.target()).collect();
        let roots = diagram
            .boxes()
            .filter(|b| b.shape() == Shape::Class || !targets.contains(&b.id()));
        let mut lines: Vec<_> = roots
            .map(|b| describe(diagram, b.id(), false, &mut HashSet::new()))
            .collect();
        lines.sort();
        lines
    }

    fn run_entry(entry: &Value) -> Result<(), Failed> {
        let file = |key: &str| {
            let name = entry[key].as_str();
            name.map(|name| read_file(&folder("tests/uml").join(name))).transpose()
        };
        let expected = CoShaMo::from_yaml(&file("coshamo")?.ok_or("no coshamo")?)?;
        let uml = file("uml")?.ok_or("no uml")?;
        if let Some(shex) = file("shex")? {
            let schema = ShExParser::parse(&shex, None, &IriS::new_unchecked("http://example.org/"))?;
            // The same options as `rudof convert`
            let options = ConversionOptions::new().with_outline(true);
            let coshamo = ShEx2CoShaMo::new(options).convert(&schema)?;
            check("ShEx to CoShaMo", &coshamo, &expected)?;
            // The equality of the models does not include the order
            if coshamo.to_yaml() != expected.to_yaml() {
                return Err(format!("The order in ShEx to CoShaMo\n{}", coshamo.to_yaml()).into());
            }
        }

        let diagram = read_plantuml(&uml)?;
        check("UML to CoShaMo", &Uml2CoShaMo::new().convert(&diagram)?, &expected)?;

        let drawn = draw(&expected, entry["collapse"].as_bool().unwrap_or(true))?;
        let (actual, wanted) = (describe_all(&read_plantuml(&drawn)?), describe_all(&diagram));
        if actual != wanted {
            let (actual, wanted) = (actual.join("\n"), wanted.join("\n"));
            return Err(format!("CoShaMo to UML\nexpected:\n{wanted}\nactual:\n{actual}\n{drawn}").into());
        }
        round_trip(&expected)
    }

    /// Reads back the diagram of a model, with text for the small expressions and without it.
    fn round_trip(coshamo: &CoShaMo) -> Result<(), Failed> {
        for collapse in [true, false] {
            let plantuml = draw(coshamo, collapse)?;
            let step = format!("Round trip with collapse = {collapse}\n{plantuml}");
            let diagram = read_plantuml(&plantuml).map_err(|e| format!("{step}\n{e}"))?;
            let again = Uml2CoShaMo::new().convert(&diagram);
            check(&step, &again.map_err(|e| format!("{step}\n{e}"))?, coshamo)?;
        }
        Ok(())
    }

    fn manifest_tests() -> Vec<Trial> {
        let manifest = read_file(&folder("tests/uml/manifest.jsonld")).expect("the manifest should exist");
        let manifest: Value = serde_json::from_str(&manifest).expect("the manifest should be JSON");
        let entries = manifest["@graph"][0]["entries"].as_array().cloned().unwrap_or_default();
        assert!(!entries.is_empty());
        entries
            .into_iter()
            .map(|entry| {
                let name = entry["name"].as_str().unwrap_or_default().to_owned();
                Trial::test(name, move || run_entry(&entry))
            })
            .collect()
    }

    fn coshamo_suite_tests() -> Vec<Trial> {
        let files = fs::read_dir(folder("../coshamo/tests/suite")).expect("the suite of coshamo should exist");
        let files = files.filter_map(|file| Some(file.ok()?.path()));
        files
            .filter(|path| path.extension().is_some_and(|extension| extension == "yaml"))
            .map(|path| {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                Trial::test(format!("coshamo::{name}"), move || {
                    round_trip(&CoShaMo::from_yaml(&read_file(&path)?)?)
                })
            })
            .collect()
    }

    pub fn main() {
        let mut tests = manifest_tests();
        tests.extend(coshamo_suite_tests());
        libtest_mimic::run(&Arguments::from_args(), tests).exit();
    }
}

fn main() {
    #[cfg(not(target_family = "wasm"))]
    run::main();
}

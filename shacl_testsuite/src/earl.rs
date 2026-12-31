//! The implementation report of rudof for the W3C, in EARL.
//!
//! The page <https://w3c.github.io/data-shapes/shacl12-test-suite/reports.html> reads the reports.

use crate::TestSuiteError;
use crate::run_result::SuiteRunResult;
use crate::runner::{Engine, TestOutcome};
use crate::suite::git;
use chrono::{SecondsFormat, Utc};
use oxrdf::Triple;
use oxrdf::vocab::rdf;
use oxttl::TurtleSerializer;
use rudof_earl::model::{Assertion, Outcome, TestResult};
use rudof_earl::report::{Assertor, EarlReport};
use rudof_earl::{Release, Software};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, XsdDateTime};
use rudof_rdf::rdf_core::vocabs::{DctVocab, DoapVocab, EarlVocab, FoafVocab};
use rudof_rdf::rdf_impl::OxigraphInMemory;
use std::path::Path;

/// `earl:subject`
const TOOL: &str = "https://github.com/rudof-project/rudof";
/// `earl:assertedBy`
const ORG: &str = "https://github.com/rudof-project";
const HOMEPAGE: &str = "https://rudof-project.github.io/rudof/";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The data of a report that is not in the results of the tests
#[derive(Debug, Clone)]
pub struct ReportInfo {
    /// The IRI where the W3C publishes the report
    pub document: Option<IriS>,
    /// For example `SHACL 1.2`
    pub language: &'static str,
    pub suite_commit: Option<String>,
    /// The commit of rudof. It ends with `-dirty` if the sources have changes
    pub rudof_commit: Option<String>,
    pub date: XsdDateTime,
}

impl ReportInfo {
    /// `suite_name` is the name of the folder of the suite in the W3C repository
    pub fn new(suite_name: &str, date: &str) -> Result<Self, TestSuiteError> {
        let (language, file) = match suite_name {
            "shacl12-test-suite" => ("SHACL 1.2", Some("rudof-shacl12-earl.ttl")),
            "data-shapes-test-suite" => ("SHACL 1.0", Some("rudof-shacl-earl.ttl")),
            _ => ("SHACL", None),
        };
        let document = file.map(|f| format!("https://w3c.github.io/data-shapes/{suite_name}/reports/{f}"));
        Ok(Self {
            document: document.map(|d| IriS::new_unchecked(&d)),
            language,
            suite_commit: None,
            rudof_commit: None,
            date: XsdDateTime::new(date).map_err(|e| TestSuiteError::Report(e.to_string()))?,
        })
    }

    /// The data for the report of `result`, with the current time
    pub fn for_run(result: &SuiteRunResult) -> Result<Self, TestSuiteError> {
        let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
        let info = Self::new(&result.suite_name, &now)?;
        Ok(Self {
            suite_commit: result.suite_commit.clone(),
            rudof_commit: rudof_commit(),
            ..info
        })
    }

    fn description(&self, engine: Engine) -> String {
        let engine = match engine {
            Engine::Both => "native and SPARQL engines".to_owned(),
            one => format!("{one} engine"),
        };
        let commit = self
            .suite_commit
            .as_ref()
            .map(|c| format!(" of https://github.com/w3c/data-shapes at commit {c}"))
            .unwrap_or_default();
        format!(
            "rudof is a Rust library and a command line tool for RDF 1.2, ShEx, SHACL 1.2, SPARQL 1.2, DCTAP, Property Graphs, etc. \
             It provides binaries for Linux, macOS, and Windows, Docker and WebAssembly, as well as Python bindings. \
             This report is for the {} test suite{commit}, with the {engine}. \
             The property earl:info has the reason of each failed or untested case.",
            self.language
        )
    }
}

fn rudof_commit() -> Option<String> {
    let args = "-c diff.ignoreSubmodules=all describe --always --dirty --abbrev=12 --exclude=*";
    let args: Vec<_> = args.split(' ').collect();
    git(Path::new(env!("CARGO_MANIFEST_DIR")), &args)
}

/// Writes the results as an EARL report in Turtle. With `only_failed`, the report has only the
/// tests that failed.
pub fn earl_report(result: &SuiteRunResult, info: &ReportInfo, only_failed: bool) -> Result<String, TestSuiteError> {
    let iri = |iri: &str| Object::iri(IriS::new_unchecked(iri));
    let name = match &info.rudof_commit {
        Some(commit) => format!("rudof {VERSION} (commit {commit})"),
        None => format!("rudof {VERSION}"),
    };
    let software = Software::new(iri(TOOL))
        .with_name(&name)
        .with_description(info.description(result.engine))
        .with_homepage(IriS::new_unchecked(HOMEPAGE))
        .with_programming_language("Rust")
        .with_developer(iri(ORG))
        .with_release(Release::new(VERSION).with_name(&name));

    let selected = result
        .results
        .iter()
        .filter(|r| !only_failed || matches!(r.outcome, TestOutcome::Failed(_)));
    let assertions = selected.map(|r| {
        let mut test = match &r.outcome {
            TestOutcome::Passed => TestResult::passed(),
            TestOutcome::Failed(_) => TestResult::failed(),
            TestOutcome::Untested(_) => TestResult::new(Outcome::Untested),
        };
        if let Some(reason) = r.outcome.short_reason() {
            test = test.with_info(ConcreteLiteral::str(&reason));
        }
        Assertion::new(iri(TOOL), iri(&r.entry.entry), test.with_date(info.date.clone())).with_asserted_by(iri(ORG))
    });

    let mut report = EarlReport::new()
        .with_title(format!("rudof {} implementation report", info.language))
        .with_issued(info.date.clone())
        .with_maker(iri(ORG))
        .with_primary_topic(iri(TOOL))
        .with_software_item(software)
        .with_assertions(assertions.collect());
    if let Some(document) = &info.document {
        report = report.with_document(document.clone());
    }

    let failed = |e: &dyn std::fmt::Display| TestSuiteError::Report(e.to_string());
    let mut graph = OxigraphInMemory::new();
    report.to_rdf(&mut graph).map_err(|e| failed(&e))?;
    Assertor::new(iri(ORG))
        .with_type(FoafVocab::foaf_organization())
        .with_name("rudof project")
        .with_homepage(IriS::new_unchecked(ORG))
        .to_rdf(&mut graph)
        .map_err(|e| failed(&e))?;
    turtle(&graph).map_err(|e| failed(&e))
}

/// Writes `graph` with its triples in a fixed order. The serializer of the graph changes the
/// order in each run.
fn turtle(graph: &OxigraphInMemory) -> anyhow::Result<String> {
    let mut triples: Vec<Triple> = graph.triples()?.collect();
    triples.sort_by_cached_key(|t| {
        // The generated labels have a counter: `b2` is before `b10`
        let subject = t.subject.to_string();
        let is_type = t.predicate == rdf::TYPE;
        let position = (
            t.subject.is_blank_node(),
            subject.starts_with("_:").then_some(subject.len()),
        );
        (
            position,
            subject,
            !is_type,
            t.predicate.to_string(),
            t.object.to_string(),
        )
    });
    let mut writer = TurtleSerializer::new()
        .with_prefix("dct", DctVocab::dct().as_str())?
        .with_prefix("doap", DoapVocab::doap().as_str())?
        .with_prefix("earl", EarlVocab::earl().as_str())?
        .with_prefix("foaf", FoafVocab::foaf().as_str())?
        .with_prefix("xsd", "http://www.w3.org/2001/XMLSchema#")?
        .for_writer(Vec::new());
    for triple in &triples {
        writer.serialize_triple(triple)?;
    }
    Ok(String::from_utf8(writer.finish()?)?)
}

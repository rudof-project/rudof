use crate::TestSuiteError;
use oxrdf::{NamedNode, Term};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfsVocab, TestManifestVocab};
use rudof_rdf::rdf_core::{NeighsRDF, RDFFormat};
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use std::collections::HashSet;
use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

/// The `mf:assumedTestBase` of the suite. It is the base IRI of the tests and of their files.
pub const TESTS_BASE: &str = "https://w3c.github.io/rdf-tests/sparql-rl/";
const TOP_MANIFEST: &str = "manifest-sparql-rl.ttl";
/// The vocabulary of the types and the actions of the tests
const SRLT: &str = "http://www.w3.org/ns/sparql-rl-tests#";

/// The type of a test
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestKind {
    PositiveSyntax,
    NegativeSyntax,
    PositiveWellFormedness,
    NegativeWellFormedness,
    PositiveStratification,
    NegativeStratification,
    Eval,
    /// A type that the runner does not support
    Other(String),
}

impl From<&str> for TestKind {
    fn from(name: &str) -> Self {
        match name {
            "RulesPositiveSyntaxTest" => Self::PositiveSyntax,
            "RulesNegativeSyntaxTest" => Self::NegativeSyntax,
            "RulesPositiveWellFormednessTest" => Self::PositiveWellFormedness,
            "RulesNegativeWellFormednessTest" => Self::NegativeWellFormedness,
            "RulesPositiveStratificationTest" => Self::PositiveStratification,
            "RulesNegativeStratificationTest" => Self::NegativeStratification,
            "RulesEvalTest" => Self::Eval,
            other => Self::Other(other.to_owned()),
        }
    }
}

impl Display for TestKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PositiveSyntax => "RulesPositiveSyntaxTest",
            Self::NegativeSyntax => "RulesNegativeSyntaxTest",
            Self::PositiveWellFormedness => "RulesPositiveWellFormednessTest",
            Self::NegativeWellFormedness => "RulesNegativeWellFormednessTest",
            Self::PositiveStratification => "RulesPositiveStratificationTest",
            Self::NegativeStratification => "RulesNegativeStratificationTest",
            Self::Eval => "RulesEvalTest",
            Self::Other(name) => name,
        })
    }
}

/// A file of the suite
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFile {
    pub path: PathBuf,
    /// The base IRI to read the file
    pub iri: String,
}

/// One test of a manifest
#[derive(Debug, Clone)]
pub struct ManifestTestEntry {
    /// For example `https://w3c.github.io/rdf-tests/sparql-rl/syntax/test_1`
    pub iri: String,
    pub kind: TestKind,
    /// `mf:name`, for example `syntax-ruleset-structure-01.srl`
    pub name: Option<String>,
    pub comment: Option<String>,
    pub rules: TestFile,
    /// The data of an evaluation test
    pub data: Option<TestFile>,
    /// The expected inference graph of an evaluation test
    pub result: Option<TestFile>,
}

impl ManifestTestEntry {
    /// The name of the test in the suite, for example `syntax/test_1`
    pub fn key(&self) -> &str {
        self.iri.strip_prefix(TESTS_BASE).unwrap_or(&self.iri)
    }

    /// The folder of the test, for example `syntax`
    pub fn directory(&self) -> &str {
        self.key().rsplit_once('/').map_or("", |(directory, _)| directory)
    }

    /// `true` if `name` is the IRI of the test, its name, the last part of its name, its `mf:name`, or a
    /// folder that has it
    pub fn matches(&self, name: &str) -> bool {
        let key = self.key();
        let name = name.strip_prefix(TESTS_BASE).unwrap_or(name).trim_end_matches('/');
        key == name
            || self.name.as_deref() == Some(name)
            || key.strip_prefix(name).is_some_and(|rest| rest.starts_with('/'))
            || (!name.contains('/') && key.rsplit('/').next() == Some(name))
    }
}

impl Display for ManifestTestEntry {
    /// The key, and the `mf:name` if it says more. Many keys are only a number, such as `syntax/test_1`
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let key = self.key();
        f.write_str(key)?;
        match &self.name {
            Some(name) if key.rsplit('/').next() != Some(name) => write!(f, " ({name})"),
            _ => Ok(()),
        }
    }
}

/// All the tests of the suite in the folder `root`, in the order of the manifests. They include the tests of
/// an unsupported type.
pub fn read_entries(root: &Path) -> Result<Vec<ManifestTestEntry>, TestSuiteError> {
    let mut entries = Vec::new();
    let top = test_file(root, &format!("{TESTS_BASE}{TOP_MANIFEST}"))
        .map_err(|error| manifest_error(root.join(TOP_MANIFEST), error))?;
    walk(root, top, &mut HashSet::new(), &mut entries)?;
    Ok(entries)
}

fn manifest_error(path: PathBuf, error: String) -> TestSuiteError {
    TestSuiteError::Manifest { path, error }
}

fn walk(
    root: &Path,
    file: TestFile,
    visited: &mut HashSet<String>,
    entries: &mut Vec<ManifestTestEntry>,
) -> Result<(), TestSuiteError> {
    if !visited.insert(file.iri.clone()) {
        return Ok(());
    }
    let (includes, tests) = read_manifest(root, &file).map_err(|error| manifest_error(file.path, error))?;
    entries.extend(tests);
    for include in includes {
        walk(root, include, visited, entries)?;
    }
    Ok(())
}

/// The manifests that a manifest includes, and its tests
fn read_manifest(root: &Path, file: &TestFile) -> Result<(Vec<TestFile>, Vec<ManifestTestEntry>), String> {
    let graph = ManifestGraph::read(file)?;
    let manifest = Term::from(NamedNode::new_unchecked(&file.iri));

    let mut includes = Vec::new();
    for include in graph.members(&manifest, TestManifestVocab::MF_INCLUDE)? {
        includes.push(graph.file(root, &include)?);
    }
    let mut tests = Vec::new();
    for test in graph.members(&manifest, TestManifestVocab::MF_ENTRIES)? {
        tests.push(graph.test(root, &test).map_err(|e| format!("{test}: {e}"))?);
    }
    Ok((includes, tests))
}

/// The file of the suite with the IRI `iri`
fn test_file(root: &Path, iri: &str) -> Result<TestFile, String> {
    let name = iri
        .strip_prefix(TESTS_BASE)
        .ok_or_else(|| format!("<{iri}> is not a file of the test suite"))?;
    Ok(TestFile {
        path: root.join(name),
        iri: iri.to_owned(),
    })
}

struct ManifestGraph(OxigraphInMemory);

impl ManifestGraph {
    fn read(file: &TestFile) -> Result<Self, String> {
        read_turtle(file).map(Self)
    }

    fn value(&self, subject: &Term, property: &str) -> Result<Option<Term>, String> {
        let objects = self.0.objects_for(subject, &NamedNode::new_unchecked(property));
        Ok(objects.map_err(|e| e.to_string())?.into_iter().next())
    }

    fn required(&self, subject: &Term, property: &str) -> Result<Term, String> {
        self.value(subject, property)?
            .ok_or_else(|| format!("there is no <{property}>"))
    }

    fn text(&self, subject: &Term, property: &str) -> Result<Option<String>, String> {
        Ok(match self.value(subject, property)? {
            Some(Term::Literal(literal)) => Some(literal.value().to_owned()),
            _ => None,
        })
    }

    /// The members of the list in `property`
    fn members(&self, subject: &Term, property: &str) -> Result<Vec<Term>, String> {
        let mut members = Vec::new();
        let mut next = self.value(subject, property)?;
        while let Some(node) = next.filter(|node| !is_nil(node)) {
            members.push(self.required(&node, RdfVocab::RDF_FIRST)?);
            next = self.value(&node, RdfVocab::RDF_REST)?;
        }
        Ok(members)
    }

    fn file(&self, root: &Path, term: &Term) -> Result<TestFile, String> {
        match term {
            Term::NamedNode(iri) => test_file(root, iri.as_str()),
            other => Err(format!("{other} is not a file")),
        }
    }

    fn test(&self, root: &Path, test: &Term) -> Result<ManifestTestEntry, String> {
        let Term::NamedNode(iri) = test else {
            return Err("a test must have an IRI".to_owned());
        };
        let kind = match self.required(test, RdfVocab::RDF_TYPE)? {
            Term::NamedNode(kind) => TestKind::from(kind.as_str().strip_prefix(SRLT).unwrap_or(kind.as_str())),
            other => return Err(format!("{other} is not a type")),
        };
        let action = self.required(test, TestManifestVocab::MF_ACTION)?;
        let optional_file = |subject: &Term, property: &str| {
            let file = self.value(subject, property)?;
            file.map(|file| self.file(root, &file)).transpose()
        };
        let (rules, data) = match optional_file(&action, &format!("{SRLT}ruleset"))? {
            Some(rules) => (rules, optional_file(&action, &format!("{SRLT}data"))?),
            None => (self.file(root, &action)?, None),
        };
        Ok(ManifestTestEntry {
            iri: iri.as_str().to_owned(),
            kind,
            name: self.text(test, TestManifestVocab::MF_NAME)?,
            comment: self.text(test, RdfsVocab::RDFS_COMMENT)?,
            rules,
            data,
            result: optional_file(test, TestManifestVocab::MF_RESULT)?,
        })
    }
}

fn is_nil(term: &Term) -> bool {
    matches!(term, Term::NamedNode(iri) if iri.as_str() == RdfVocab::RDF_NIL)
}

pub(crate) fn read_turtle(file: &TestFile) -> Result<OxigraphInMemory, String> {
    OxigraphInMemory::from_path(&file.path, &RDFFormat::Turtle, Some(&file.iri), &ReaderMode::Strict)
        .map_err(|e| format!("{}: {e}", file.path.display()))
}

use crate::TestSuiteError;
use crate::manifest::ManifestGraph;
use crate::manifest::criterion::{criterion_rank, default_criterion};
use oxrdf::{NamedNode, NamedOrBlankNode, Term};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfsVocab, TestManifestVocab};
use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

/// The base IRI of the test suite, for the folder `tests`
const TESTS_BASE: &str = "urn:x-shacl-test:/";

/// The `rdf:type` of a test
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestKind {
    Validate,
    EvalNodeExpr,
    EvalOrder,
    Infer,
    /// A type that the runner does not support
    Other(String),
}

impl From<&str> for TestKind {
    fn from(name: &str) -> Self {
        match name {
            "Validate" => Self::Validate,
            "EvalNodeExpr" => Self::EvalNodeExpr,
            "EvalOrder" => Self::EvalOrder,
            "Infer" => Self::Infer,
            other => Self::Other(other.to_owned()),
        }
    }
}

impl Display for TestKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Validate => "Validate",
            Self::EvalNodeExpr => "EvalNodeExpr",
            Self::EvalOrder => "EvalOrder",
            Self::Infer => "Infer",
            Self::Other(name) => name,
        })
    }
}

/// One test of a manifest
#[derive(Debug, Clone)]
pub struct ManifestTestEntry {
    /// The IRI of the test, for example `urn:x-shacl-test:/core/node/and-001`
    pub entry: String,
    /// The file that defines the test
    pub path: PathBuf,
    /// The position of the test in the `mf:entries` of the file
    pub index: usize,
    pub kind: TestKind,
    pub label: Option<String>,
    /// The conformance criteria of the test, for example `Core`
    pub criteria: Vec<String>,
    /// For example `approved` or `proposed`
    pub status: Option<String>,
}

impl ManifestTestEntry {
    /// The name of the test in the suite, for example `core/node/and-001`
    pub fn key(&self) -> &str {
        self.entry.strip_prefix(TESTS_BASE).unwrap_or(&self.entry)
    }

    /// `true` if `name` is the IRI of the test, its name, the last part of its name, or a folder that has it
    pub fn matches(&self, name: &str) -> bool {
        let key = self.key();
        let name = name.strip_prefix(TESTS_BASE).unwrap_or(name).trim_end_matches('/');
        key == name
            || key.strip_prefix(name).is_some_and(|rest| rest.starts_with('/'))
            || (!name.contains('/') && key.rsplit('/').next() == Some(name))
    }

    pub fn is_approved(&self) -> bool {
        self.status.as_deref() == Some("approved")
    }
}

/// Walks a test suite's `mf:include` tree from `tests/manifest.ttl`
pub struct ManifestWalker {
    tests_root: PathBuf,
}

impl ManifestWalker {
    pub fn new(suite_root: impl Into<PathBuf>) -> Self {
        Self {
            tests_root: suite_root.into().join("tests"),
        }
    }

    /// All the tests, also the ones that are not approved and the ones of an unsupported type
    pub fn entries(&self) -> Result<Vec<ManifestTestEntry>, TestSuiteError> {
        let mut out = Vec::new();
        self.walk(Path::new("manifest.ttl"), &mut out)?;
        Ok(out)
    }

    fn walk(&self, rel_path: &Path, out: &mut Vec<ManifestTestEntry>) -> Result<(), TestSuiteError> {
        let disk_path = self.tests_root.join(rel_path);
        let base = format!("{TESTS_BASE}{}", rel_path.display());
        let graph = ManifestGraph::new_with_base(&disk_path, &base)?;
        let subject = NamedOrBlankNode::NamedNode(NamedNode::new_unchecked(base));

        let mf_include: NamedNode = TestManifestVocab::mf_include().into();
        for include in graph.values(&subject, &mf_include)? {
            if let Some(rel) = as_urn_path(&include) {
                self.walk(Path::new(rel), out)?;
            }
        }

        for (index, entry) in graph.entries().iter().enumerate() {
            if let Term::NamedNode(iri) = entry {
                out.push(read_entry(&graph, iri, index, &disk_path)?);
            }
        }

        Ok(())
    }
}

fn read_entry(
    graph: &ManifestGraph,
    iri: &NamedNode,
    index: usize,
    path: &Path,
) -> Result<ManifestTestEntry, TestSuiteError> {
    let subject = NamedOrBlankNode::NamedNode(iri.clone());
    let kind = graph
        .value(&subject, &RdfVocab::rdf_type().into())?
        .and_then(|t| local_name(&t))
        .unwrap_or_default();
    let label = match graph.value(&subject, &RdfsVocab::rdfs_label().into())? {
        Some(Term::Literal(label)) => Some(label.value().to_owned()),
        _ => None,
    };
    let status = graph
        .value(&subject, &TestManifestVocab::mf_status().into())?
        .and_then(|s| local_name(&s));
    let mut criteria: Vec<String> = graph
        .values(&subject, &TestManifestVocab::mf_requires().into())?
        .iter()
        .filter_map(local_name)
        .collect();
    criteria.sort_by_key(|c| (criterion_rank(c), c.clone()));

    let mut entry = ManifestTestEntry {
        entry: iri.as_str().to_owned(),
        path: path.to_path_buf(),
        index,
        kind: TestKind::from(kind.as_str()),
        label,
        criteria,
        status,
    };
    if entry.criteria.is_empty() {
        entry.criteria.push(default_criterion(entry.key()).to_owned());
    }
    Ok(entry)
}

fn local_name(term: &Term) -> Option<String> {
    match term {
        Term::NamedNode(iri) => {
            let iri = iri.as_str();
            Some(iri.rsplit(['#', '/']).next().unwrap_or(iri).to_owned())
        },
        _ => None,
    }
}

/// Strips the base off a resolved `mf:include` IRI
fn as_urn_path(term: &Term) -> Option<&str> {
    match term {
        Term::NamedNode(iri) => iri.as_str().strip_prefix(TESTS_BASE),
        _ => None,
    }
}

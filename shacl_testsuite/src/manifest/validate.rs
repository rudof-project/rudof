use crate::TestSuiteError;
use crate::manifest::{Manifest, ManifestEntry, ManifestGraph};
use oxrdf::{NamedOrBlankNode, Term};
use rudof_rdf::rdf_core::vocabs::{ShaclTestVocab, TestManifestVocab};
use rudof_rdf::rdf_core::{RDFFormat, Rdf};
use shacl::ast::ASTSchema;
use shacl::rdf::ShaclParser;
use shacl::validator::report::ValidationReport;
use shacl::validator::store::{Graph, Store};
use sparql_service::RdfData;
use std::path::Path;

/// A manifest for `sht:Validate` tests
pub type ValidateManifest = Manifest<TestInstance<RdfData>>;

/// One `sht:Validate` test case
pub struct TestInstance<RDF: Rdf> {
    pub data: RDF,
    pub shapes: ASTSchema,
    /// The expected report, or `None` if the test expects a failure (`sht:Failure`)
    pub report: Option<ValidationReport>,
}

impl<RDF: Rdf> TestInstance<RDF> {
    pub fn new(data: RDF, shapes: ASTSchema, report: Option<ValidationReport>) -> Self {
        Self { data, shapes, report }
    }
}

impl ManifestEntry for TestInstance<RdfData> {
    fn parse(manifest: &mut ManifestGraph, entry: NamedOrBlankNode) -> Result<Self, TestSuiteError> {
        let action: NamedOrBlankNode = manifest
            .required_value(&entry, &TestManifestVocab::mf_action().into())?
            .try_into()?;

        let results = manifest.required_value(&entry, &TestManifestVocab::mf_result().into())?;
        let report = if results == Term::NamedNode(ShaclTestVocab::sht_failure().into()) {
            None
        } else {
            Some(
                ValidationReport::parse(manifest.store_mut(), results)
                    .map_err(|e| TestSuiteError::Validation(e.to_string()))?,
            )
        };

        let data_graph_iri = manifest.required_value(&action, &ShaclTestVocab::sht_data_graph().into())?;
        let shapes_graph_iri = manifest.required_value(&action, &ShaclTestVocab::sht_shapes_graph().into())?;

        let data_graph_path = graph_path(data_graph_iri.to_string());
        let shapes_graph_path = graph_path(shapes_graph_iri.to_string());
        let base = manifest.base();

        let data = Graph::from_path(Path::new(&data_graph_path), &RDFFormat::Turtle, Some(base))
            .map_err(|e| TestSuiteError::Validation(e.to_string()))?;

        let shapes = Graph::from_path(Path::new(&shapes_graph_path), &RDFFormat::Turtle, Some(base))
            .map_err(|e| TestSuiteError::Validation(e.to_string()))?;

        let schema = ShaclParser::new(shapes.store().clone())
            .parse()
            .map_err(|e| TestSuiteError::Validation(e.to_string()))?;

        Ok(Self::new(data.store().clone(), schema, report))
    }
}

/// Turns an IRI of a graph into a path on disk
pub(crate) fn graph_path(term: String) -> String {
    let mut chars = term.chars();
    chars.next();
    chars.next_back();
    chars.as_str().to_owned().replace("file:/", "")
}

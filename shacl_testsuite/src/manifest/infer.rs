use crate::TestSuiteError;
use crate::manifest::validate::graph_path;
use crate::manifest::{Manifest, ManifestEntry, ManifestGraph};
use oxrdf::{Graph, NamedOrBlankNode, Term, Triple};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, ShaclTestVocab, TestManifestVocab};
use rudof_rdf::rdf_core::{NeighsRDF, RDFFormat};
use shacl::validator::store::{Graph as ShaclGraph, Store};
use sparql_service::RdfData;
use std::path::Path;

/// A manifest for `sht:Infer` tests
pub type InferManifest = Manifest<InferTest>;

/// What the execution of the rules must produce
#[derive(Debug)]
pub enum ExpectedInference {
    /// The inferred triples
    Graph(Box<Graph>),
    /// `sht:Failure`
    Failure,
}

/// One `sht:Infer` test case
pub struct InferTest {
    pub data: RdfData,
    pub shapes: RdfData,
    pub expected: ExpectedInference,
}

impl ManifestEntry for InferTest {
    fn parse(manifest: &mut ManifestGraph, entry: NamedOrBlankNode) -> Result<Self, TestSuiteError> {
        let action: NamedOrBlankNode = manifest
            .required_value(&entry, &TestManifestVocab::mf_action().into())?
            .try_into()?;
        let data_graph = manifest.required_value(&action, &ShaclTestVocab::sht_data_graph().into())?;
        let shapes_graph = manifest.required_value(&action, &ShaclTestVocab::sht_shapes_graph().into())?;

        let data = read_graph(manifest, &data_graph)?;
        let shapes = read_graph(manifest, &shapes_graph)?;

        let result = manifest.required_value(&entry, &TestManifestVocab::mf_result().into())?;
        let expected = if result == Term::NamedNode(ShaclTestVocab::sht_failure().into()) {
            ExpectedInference::Failure
        } else if result == Term::NamedNode(RdfVocab::rdf_nil().into()) {
            ExpectedInference::Graph(Box::default())
        } else if let Term::NamedNode(_) = result {
            ExpectedInference::Graph(Box::new(to_graph(read_graph(manifest, &result)?)?))
        } else {
            ExpectedInference::Graph(Box::new(triples_of_list(manifest, result)?))
        };

        Ok(Self { data, shapes, expected })
    }
}

/// Reads the Turtle file that `iri` points to
fn read_graph(manifest: &ManifestGraph, iri: &Term) -> Result<RdfData, TestSuiteError> {
    let path = graph_path(iri.to_string());
    let graph = ShaclGraph::from_path(Path::new(&path), &RDFFormat::Turtle, Some(manifest.base()))
        .map_err(|e| TestSuiteError::Validation(e.to_string()))?;
    Ok(graph.store().clone())
}

fn to_graph(data: RdfData) -> Result<Graph, TestSuiteError> {
    Ok(data.triples()?.collect())
}

/// A list of `( subject predicate object )` lists, as the triples they stand for
fn triples_of_list(manifest: &ManifestGraph, head: Term) -> Result<Graph, TestSuiteError> {
    let mut graph = Graph::new();
    for member in manifest.list(head)? {
        let [subject, predicate, object]: [Term; 3] = manifest
            .list(member.clone())?
            .try_into()
            .map_err(|_| TestSuiteError::Validation(format!("{member} is not a list of three terms")))?;
        let subject: NamedOrBlankNode = subject.try_into()?;
        let Term::NamedNode(predicate) = predicate else {
            return Err(TestSuiteError::Validation(format!("{predicate} is not a predicate")));
        };
        graph.insert(&Triple::new(subject, predicate, object));
    }
    Ok(graph)
}

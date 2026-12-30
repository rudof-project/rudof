use crate::{Result, errors::ShaclError, formats::ShaclFormat};
use rudof_rdf::rdf_impl::{BlankNodeRenames, OxigraphInMemory};
use shacl::ir::IRSchema;
use shacl::rdf::ShaclParser;
use shacl::validator::RecursionSemantics;
use sparql_service::RdfData;
use std::borrow::Cow;
use std::ops::Deref;

/// The SHACL shapes in use, with the document they come from.
#[derive(Debug)]
pub(crate) struct LoadedShapes {
    schema: IRSchema,
    /// `None` if the shapes are part of the data, or the result of a conversion.
    document: Option<ShapesDocument>,
}

/// A document with SHACL shapes, before their compilation.
#[derive(Debug)]
pub(crate) struct ShapesDocument {
    pub(super) graph: OxigraphInMemory,
    /// See `InputSpec::document_id`.
    pub(super) id: Option<String>,
    pub(super) source_name: String,
    pub(super) format: ShaclFormat,
    pub(super) recursion_semantics: RecursionSemantics,
}

impl From<IRSchema> for LoadedShapes {
    fn from(schema: IRSchema) -> Self {
        Self { schema, document: None }
    }
}

impl Deref for LoadedShapes {
    type Target = IRSchema;

    fn deref(&self) -> &IRSchema {
        &self.schema
    }
}

impl LoadedShapes {
    pub(super) fn read(document: ShapesDocument) -> Result<Self> {
        Ok(Self {
            schema: document.compile()?,
            document: Some(document),
        })
    }

    /// The shapes to use with `data`. A label of a blank node names a node only inside its document. If the
    /// data has a label of the shapes and it comes from another document, the node of the shapes gets a new
    /// one. This is not possible when the shapes are loaded, because the data can change later.
    pub(super) fn for_data(&self, data: &RdfData) -> Result<Cow<'_, IRSchema>> {
        let shapes = Cow::Borrowed(&self.schema);
        let (Some(document), Some(data)) = (&self.document, data.backend().as_in_memory()) else {
            return Ok(shapes);
        };
        let same_document = document.id.as_ref().and_then(|id| data.blank_nodes_of(id));
        let renames = match same_document {
            Some(renames) => Cow::Borrowed(renames),
            None => Cow::Owned(document.graph.blank_node_conflicts(data)),
        };
        if renames.is_empty() {
            return Ok(shapes);
        }
        Ok(Cow::Owned(document.compile_with(&renames)?))
    }
}

impl ShapesDocument {
    pub(super) fn compile(&self) -> Result<IRSchema> {
        self.compile_with(&BlankNodeRenames::new())
    }

    fn compile_with(&self, renames: &BlankNodeRenames) -> Result<IRSchema> {
        let error = |error: String| ShaclError::FailedParsingShaclSchema {
            source_name: self.source_name.clone(),
            format: self.format.to_string(),
            error,
        };
        let mut graph = self.graph.clone();
        if !renames.is_empty() {
            graph = graph.with_renamed_blank_nodes(renames);
        }
        let schema = ShaclParser::new(graph).parse().map_err(|e| error(e.to_string()))?;
        let schema = IRSchema::compile_with_recursion(&schema, self.recursion_semantics);
        Ok(schema.map_err(|e| error(e.to_string()))?)
    }
}

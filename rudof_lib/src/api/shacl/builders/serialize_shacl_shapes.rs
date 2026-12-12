use crate::{Result, Rudof, api::shacl::ShaclOperations, formats::ShaclFormat};
use rudof_viz::VizEngine;
use std::io;

/// Builder for `serialize_shacl_schema` operation.
///
/// Provides a fluent interface for configuring and executing schema serialization
/// operations with optional parameters.
pub struct SerializeShaclShapesBuilder<'a, W: io::Write> {
    rudof: &'a Rudof,
    writer: &'a mut W,
    shacl_format: Option<&'a ShaclFormat>,
    viz_engine: Option<&'a VizEngine>,
}

impl<'a, W: io::Write> SerializeShaclShapesBuilder<'a, W> {
    /// Creates a new builder instance.
    ///
    /// This is called internally by `Rudof::serialize_shacl_schema()` and should not
    /// be constructed directly.
    pub(crate) fn new(rudof: &'a Rudof, writer: &'a mut W) -> Self {
        Self {
            rudof,
            writer,
            shacl_format: None,
            viz_engine: None,
        }
    }

    /// Sets the output format for schema serialization.
    ///
    /// # Arguments
    ///
    /// * `shacl_format` - The format to use when serializing the schema
    pub fn with_shacl_result_format(mut self, shacl_format: &'a ShaclFormat) -> Self {
        self.shacl_format = Some(shacl_format);
        self
    }

    /// Sets the engine that draws the visual formats (`plantuml`, `svg`, `png` and `html`).
    ///
    /// # Arguments
    ///
    /// * `viz_engine` - The engine that draws the shapes
    pub fn with_viz_engine(mut self, viz_engine: &'a VizEngine) -> Self {
        self.viz_engine = Some(viz_engine);
        self
    }

    /// Executes the schema serialization operation with the configured parameters.
    pub fn execute(self) -> Result<()> {
        <Rudof as ShaclOperations>::serialize_shacl_schema(self.rudof, self.shacl_format, self.viz_engine, self.writer)
    }
}

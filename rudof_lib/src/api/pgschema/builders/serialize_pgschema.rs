use crate::{Result, Rudof, api::pgschema::PgSchemaOperations, formats::PgSchemaFormat};
use rudof_viz::VizEngine;
use std::io;

/// Builder for the `serialize_pg_schema` operation.
pub struct SerializePgSchemaBuilder<'a, W: io::Write> {
    rudof: &'a Rudof,
    pg_schema_format: Option<&'a PgSchemaFormat>,
    viz_engine: Option<&'a VizEngine>,
    writer: &'a mut W,
}

impl<'a, W: io::Write> SerializePgSchemaBuilder<'a, W> {
    /// Create a new serialize builder.
    ///
    /// Called by `Rudof::serialize_pg_schema()`; not meant for direct
    /// construction by callers.
    pub(crate) fn new(rudof: &'a Rudof, writer: &'a mut W) -> Self {
        Self {
            rudof,
            pg_schema_format: None,
            viz_engine: None,
            writer,
        }
    }

    /// Set the output format to use when serializing the Property Graph schema.
    ///
    /// # Arguments
    /// * `pg_schema_format` - Desired output format for the Property Graph schema (e.g. one of the supported `PgSchemaFormat` variants)
    pub fn with_result_pg_schema_format(mut self, pg_schema_format: &'a PgSchemaFormat) -> Self {
        self.pg_schema_format = Some(pg_schema_format);
        self
    }

    /// Set the engine that draws the `svg`, `png` and `html` formats.
    ///
    /// The default is PlantUML for images and D3 for `html`.
    pub fn with_viz_engine(mut self, viz_engine: &'a VizEngine) -> Self {
        self.viz_engine = Some(viz_engine);
        self
    }

    /// Execute the serialization using the configured parameters.
    pub fn execute(self) -> Result<()> {
        <Rudof as PgSchemaOperations>::serialize_pgschema(
            self.rudof,
            self.pg_schema_format,
            self.viz_engine,
            self.writer,
        )
    }
}

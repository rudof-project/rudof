use crate::{
    Result,
    api::rules::InferenceReport,
    api::shacl::implementations::{
        infer_shacl, load_shacl_schema, reset_shacl_schema, reset_shacl_validation, serialize_shacl_inference,
        serialize_shacl_schema, serialize_shacl_validation_results, validate_shacl,
    },
    formats::{
        DataReaderMode, InputSpec, ResultDataFormat, ResultShaclValidationFormat, ShaclFormat, ShaclValidationMode,
        ShaclValidationSortByMode,
    },
};
use rudof_rdf_sink::RdfSink;
use rudof_viz::VizEngine;
use std::io;

/// Operations for SHACL (Shapes Constraint Language) validation.
pub trait ShaclOperations {
    /// Loads a SHACL schema from an input specification or from the currently loaded data.
    ///
    /// If `schema` is provided, the method loads the SHACL shapes from the specified input
    /// using the optional `schema_format`, `base`, and `reader_mode`.
    /// If `schema` is `None`, the method treats the currently loaded RDF data graph
    /// as the SHACL shapes graph.
    ///
    /// Either way the compiled schema is session state, not staged state: it stays
    /// loaded across
    /// [`begin_staging`](crate::api::data::DataOperations::begin_staging),
    /// a commit and a rollback alike. With the shapes in the data graph that means a
    /// schema read here can outlive the very triples it was read from.
    ///
    /// # Arguments
    ///
    /// * `schema` - Optional input specification defining the schema source
    /// * `schema_format` - Optional SHACL format (uses default if None)
    /// * `base` - Optional base IRI for resolving relative IRIs (uses default if None)
    /// * `reader_mode` - Optional parsing mode (uses default if None)
    ///
    /// # Errors
    ///
    /// Returns an error if the schema cannot be parsed or loaded.
    fn load_shacl_schema(
        &mut self,
        schema: Option<&InputSpec>,
        schema_format: Option<&ShaclFormat>,
        base: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
    ) -> Result<()>;

    /// Serializes the current SHACL schema to a writer.
    ///
    /// # Arguments
    ///
    /// * `shacl_format` - Optional output format (uses default if None)
    /// * `viz_engine` - Optional engine that draws the visual formats (PlantUML for images and
    ///   D3 for HTML if None)
    /// * `writer` - The destination to write to
    ///
    /// # Errors
    ///
    /// Returns an error if no schema is loaded or serialization fails.
    fn serialize_shacl_schema<W: io::Write>(
        &self,
        shacl_format: Option<&ShaclFormat>,
        viz_engine: Option<&VizEngine>,
        writer: &mut W,
    ) -> Result<()>;

    /// Resets the SHACL schema.
    fn reset_shacl_schema(&mut self);

    /// Executes the SHACL 1.2 inference rules of the loaded shapes on the loaded RDF data, and
    /// pushes the inferred triples into `sink`. With no data loaded, the base graph is empty.
    ///
    /// The prefixes of the data and of the shapes are declared on the sink first. The sink is
    /// not finished: the caller finishes it.
    ///
    /// # Arguments
    ///
    /// * `rule_sets` - The rule sets to run, as IRIs or prefixed names. Every rule of the
    ///   shapes graph runs if it is `None` or empty
    /// * `sink` - The destination of the inferred triples
    ///
    /// # Errors
    ///
    /// Returns an error if no shapes are loaded, if the execution of the rules fails, or if the
    /// sink rejects a triple.
    fn infer_shacl(&self, rule_sets: Option<&[String]>, sink: &mut dyn RdfSink) -> Result<InferenceReport>;

    /// Infers the triples like [`infer_shacl`](Self::infer_shacl) and writes them to `writer`
    /// in `result_format`, Turtle by default.
    ///
    /// # Errors
    ///
    /// Returns the errors of `infer_shacl`, and an error if `result_format` is not an RDF format.
    fn serialize_shacl_inference<W: io::Write>(
        &self,
        rule_sets: Option<&[String]>,
        result_format: Option<&ResultDataFormat>,
        writer: &mut W,
    ) -> Result<InferenceReport>;

    /// Validates the current RDF data using the loaded SHACL schema and shapes.
    ///
    /// If no shapes are explicitly loaded, the validation assumes that the shapes
    /// are defined within the SHACL schema itself.
    ///
    /// # Arguments
    ///
    /// * `mode` - Optional validation mode (uses default if None)
    ///
    /// # Errors
    ///
    /// Returns an error if no SHACL schema or shapes is loaded.
    fn validate_shacl(&mut self, mode: Option<&ShaclValidationMode>) -> Result<()>;

    /// Serializes the SHACL validation results to a writer.
    ///
    /// # Arguments
    ///
    /// * `shacl_validation_sort_order_mode` - Optional sorting mode for the validation results (uses default order if None)
    /// * `result_shacl_validation_format` - Optional output format for validation results (uses default if None)
    /// * `writer` - The destination to write to
    ///
    /// # Errors
    ///
    /// Returns an error if no validation results are available.
    fn serialize_shacl_validation_results<W: io::Write>(
        &self,
        shacl_validation_sort_order_mode: Option<&ShaclValidationSortByMode>,
        result_shacl_validation_format: Option<&ResultShaclValidationFormat>,
        writer: &mut W,
    ) -> Result<()>;

    /// Resets SHACL validation: clears validation results and unloads the
    /// currently loaded SHACL shapes graph. This is broader than
    /// [`reset_shacl_schema`](ShaclOperations::reset_shacl_schema), which
    /// only clears the shapes graph.
    fn reset_shacl_validation(&mut self);
}

impl ShaclOperations for crate::Rudof {
    fn load_shacl_schema(
        &mut self,
        schema: Option<&InputSpec>,
        schema_format: Option<&ShaclFormat>,
        base: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
    ) -> Result<()> {
        load_shacl_schema(self, schema, schema_format, base, reader_mode)
    }

    fn serialize_shacl_schema<W: io::Write>(
        &self,
        shacl_format: Option<&ShaclFormat>,
        viz_engine: Option<&VizEngine>,
        writer: &mut W,
    ) -> Result<()> {
        serialize_shacl_schema(self, shacl_format, viz_engine, writer)
    }

    fn infer_shacl(&self, rule_sets: Option<&[String]>, sink: &mut dyn RdfSink) -> Result<InferenceReport> {
        infer_shacl(self, rule_sets, sink)
    }

    fn serialize_shacl_inference<W: io::Write>(
        &self,
        rule_sets: Option<&[String]>,
        result_format: Option<&ResultDataFormat>,
        writer: &mut W,
    ) -> Result<InferenceReport> {
        serialize_shacl_inference(self, rule_sets, result_format, writer)
    }

    fn reset_shacl_schema(&mut self) {
        reset_shacl_schema(self)
    }

    fn validate_shacl(&mut self, mode: Option<&ShaclValidationMode>) -> Result<()> {
        validate_shacl(self, mode)
    }

    fn serialize_shacl_validation_results<W: io::Write>(
        &self,
        shacl_validation_sort_order_mode: Option<&ShaclValidationSortByMode>,
        result_shacl_validation_format: Option<&ResultShaclValidationFormat>,
        writer: &mut W,
    ) -> Result<()> {
        serialize_shacl_validation_results(
            self,
            shacl_validation_sort_order_mode,
            result_shacl_validation_format,
            writer,
        )
    }

    fn reset_shacl_validation(&mut self) {
        reset_shacl_validation(self)
    }
}

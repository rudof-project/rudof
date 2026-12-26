use crate::{
    Result,
    api::conversion::implementations::show_schema_conversion,
    formats::{
        ConversionFormat, ConversionMode, DataReaderMode, InputSpec, ResultConversionFormat, ResultConversionMode,
    },
};
use rudof_viz::VizEngine;
use std::io;

/// Conversion operations
pub trait ConversionOperations {
    /// Converts a schema from one format to another.
    ///
    /// # Arguments
    ///
    /// * `schema` - Input specification defining the schema source
    /// * `base` - Optional base IRI for resolving relative IRIs (uses default if None)
    /// * `reader_mode` - Optional parsing mode used to read the schema (uses default if None)
    /// * `input_mode` - The conversion mode for interpreting the input schema
    /// * `output_mode` - The conversion mode for generating the output schema
    /// * `input_format` - Format of the input schema
    /// * `output_format` - Format of the output schema
    /// * `shape` - Optional shape identifier to focus the conversion on a specific shape
    /// * `show_time` - Whether to include timing information in the conversion output (false by default)
    /// * `templates_folder` - Optional path to a folder containing templates for conversion (if applicable)
    /// * `output_folder` - Optional path to a folder where output files should be written
    /// * `viz_engine` - Optional visualization engine to use for image formats (SVG/PNG) in UML
    ///   output; uses `VizEngine::PlantUml` if None. Ignored for non-image formats.
    /// * `shapemap` - Optional shape map in compact syntax. The conversion from ShEx to SHACL adds it to
    ///   the shapes as targets. For other conversions, it is an error.
    /// * `writer` - The destination to write the converted schema to
    ///
    /// # Errors
    ///
    /// Returns an error if the schema cannot be loaded, converted, or serialized.
    #[expect(clippy::too_many_arguments)]
    fn show_schema_conversion<W: io::Write>(
        &mut self,
        schema: &InputSpec,
        base: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        input_mode: &ConversionMode,
        output_mode: &ResultConversionMode,
        input_format: &ConversionFormat,
        output_format: &ResultConversionFormat,
        shape: Option<&str>,
        show_time: Option<bool>,
        templates_folder: Option<&std::path::Path>,
        output_folder: Option<&std::path::Path>,
        viz_engine: Option<&VizEngine>,
        shapemap: Option<&InputSpec>,
        writer: &mut W,
    ) -> Result<()>;
}

impl ConversionOperations for crate::Rudof {
    fn show_schema_conversion<W: io::Write>(
        &mut self,
        schema: &InputSpec,
        base: Option<&str>,
        reader_mode: Option<&DataReaderMode>,
        input_mode: &ConversionMode,
        output_mode: &ResultConversionMode,
        input_format: &ConversionFormat,
        output_format: &ResultConversionFormat,
        shape: Option<&str>,
        show_time: Option<bool>,
        templates_folder: Option<&std::path::Path>,
        output_folder: Option<&std::path::Path>,
        viz_engine: Option<&VizEngine>,
        shapemap: Option<&InputSpec>,
        writer: &mut W,
    ) -> Result<()> {
        show_schema_conversion(
            self,
            schema,
            base,
            reader_mode,
            input_mode,
            output_mode,
            input_format,
            output_format,
            shape,
            show_time,
            templates_folder,
            output_folder,
            viz_engine,
            shapemap,
            writer,
        )
    }
}

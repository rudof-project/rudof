use thiserror::Error;

/// Errors that can occur during conversion operations.
#[derive(Error, Debug)]
pub enum ConversionError {
    /// The conversion input mode is not supported by Rudof.
    #[error(
        "Unsupported conversion input mode: '{mode}'. Valid modes are: 'shacl', 'shex', 'dctap', 'coshamo', 'rdf-config'"
    )]
    UnsupportedConversionMode { mode: String },

    /// The conversion result mode is not supported by Rudof.
    #[error(
        "Unsupported conversion result mode: '{mode}'. Valid modes are: 'sparql', 'shex', 'uml', 'html', 'shacl', 'shapemap', 'coshamo', 'dctap', 'rdf-config'"
    )]
    UnsupportedResultConversionMode { mode: String },

    /// The input format for conversion is not supported by Rudof.
    #[error(
        "Unsupported conversion input format: '{format}'. Valid formats are: 'csv', 'xlsx', 'shexc', 'shexj', 'turtle', 'yaml'"
    )]
    UnsupportedConversionFormat { format: String },

    /// The conversion result format is not supported by Rudof.
    #[error(
        "Unsupported result conversion format: '{format}'. Valid formats are: 'default', 'internal', 'json', 'shexc', 'shexj', 'turtle', 'plantuml', 'html', 'svg', 'png', 'yaml', 'csv'"
    )]
    UnsupportedResultConversionFormat { format: String },

    /// The format cannot be converted to ShEx.
    #[error("Cannot convert format '{format}' to ShEx. Supported formats for ShEx: 'shexc', 'shexj', 'turtle'")]
    UnsupportedConversionToShEx { format: String },

    /// The format cannot be converted to SHACL.
    #[error("Cannot convert format '{format}' to SHACL. Supported formats for SHACL: 'turtle'")]
    UnsupportedConversionToShacl { format: String },

    /// The format cannot be converted to DC-TAP.
    #[error("Cannot convert format '{format}' to DC-TAP. Supported formats for DC-TAP: 'csv', 'xlsx'")]
    UnsupportedConversionToDCTap { format: String },

    /// The result conversion format cannot be used for ShEx conversion.
    #[error(
        "Cannot use output format '{format}' for ShEx conversion. Supported formats: 'default', 'shexc', 'shexj', 'turtle'"
    )]
    UnsupportedResultConversionFormatToShEx { format: String },

    /// The format cannot be converted to CoShaMo.
    #[error("Cannot convert format '{format}' to CoShaMo. Supported formats for CoShaMo: 'yaml'")]
    UnsupportedConversionToCoShaMo { format: String },

    /// The format cannot be read as a UML diagram.
    #[error("Cannot read a UML diagram in the format '{format}'. Supported formats for UML: 'plantuml'")]
    UnsupportedConversionToUml { format: String },

    /// The result conversion format cannot be used for CoShaMo conversion.
    #[error("Cannot use output format '{format}' for CoShaMo conversion. Supported formats: 'default', 'yaml'")]
    UnsupportedResultConversionFormatToCoShaMo { format: String },

    /// The input conversion format cannot be used for rdf-config conversion.
    #[error("Cannot convert format '{format}' to rdf-config. Supported formats for rdf-config: 'yaml'")]
    UnsupportedConversionToRdfConfig { format: String },

    /// The result conversion format cannot be used for rdf-config conversion.
    #[error("Cannot use output format '{format}' for rdf-config conversion. Supported formats: 'default', 'yaml'")]
    UnsupportedResultConversionFormatToRdfConfig { format: String },

    /// The result conversion format cannot be used for DC-TAP conversion.
    #[error(
        "Cannot use output format '{format}' for DC-TAP conversion. Supported formats: 'default', 'csv', 'json', 'internal'"
    )]
    UnsupportedResultConversionFormatToDCTap { format: String },

    /// The result conversion format cannot be used for SHACL conversion.
    #[error("Cannot use output format '{format}' for SHACL conversion. Supported formats: 'default', 'turtle'")]
    UnsupportedResultConversionFormatToShacl { format: String },

    /// The result conversion format cannot be used for a shape map.
    #[error("Cannot use output format '{format}' for a shape map. Supported formats: 'default', 'json'")]
    UnsupportedResultConversionFormatToShapeMap { format: String },

    /// The conversion does not use a shape map.
    #[error(
        "The conversion from '{input_mode}' to '{output_mode}' does not use a shape map. Only the conversion from 'shex' to 'shacl' does"
    )]
    UnusedShapeMap { input_mode: String, output_mode: String },

    /// The conversion is not supported by Rudof.
    #[error("Unsupported conversion from '{input_mode}' to '{output_mode}'.")]
    UnsupportedConversion { input_mode: String, output_mode: String },

    /// Errors related to specifying the data source.
    #[error("Data source specification error: {message}")]
    DataSourceSpec { message: String },

    /// The format cannot be converted to RDF.
    #[error("Cannot convert format '{format}' to RDF. Supported formats for RDF: 'turtle'")]
    UnsupportedConversionToRDFFormat { format: String },

    /// A generic conversion error with details about the input mode, output mode, formats, and the underlying error message.
    #[error(
        "Conversion error from '{input_mode}' to '{output_mode}' with input format '{input_format}' and output format '{output_format}': {error}"
    )]
    FailedConversion {
        input_mode: String,
        output_mode: String,
        input_format: String,
        output_format: String,
        error: String,
    },
}

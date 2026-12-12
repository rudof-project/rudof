use thiserror::Error;

/// Errors that can occur when working with Property Graph schemas.
#[derive(Error, Debug)]
pub enum PgSchemaError {
    /// The Property Graph schema format specified is not supported by Rudof.
    #[error(
        "Unsupported Property Graph schema format: '{format}'. Valid formats are: compact, pgschemac, plantuml, svg, png, html"
    )]
    UnsupportedPgSchemaFormat { format: String },

    /// Errors related to specifying the data source.
    #[error("Property Graph schema source specification error: {message}")]
    DataSourceSpec { message: String },

    /// The format can be used to write a Property Graph schema, but not to read one.
    #[error(
        "Cannot read a Property Graph schema in the '{format}' format. It can only be written. Use compact instead"
    )]
    OutputOnlyPgSchemaFormat { format: String },

    /// Failed to draw the Property Graph schema.
    #[error("Failed to draw the Property Graph schema as {format}: {error}")]
    FailedDrawingPgSchema { format: String, error: String },

    /// Errors related to parsing the Property Graph schema.
    #[error("Failed to parse Property Graph schema: {error}")]
    FailedParsingPgSchema { error: String },

    /// Failed to write Property Graph schema to an output stream.
    #[error("Failed I/O operation: {error}")]
    FailedIoOperation { error: String },

    /// No Property Graph schema loaded.
    #[error("No Property Graph schema loaded")]
    NoPgschemaLoaded,

    /// No typemap loaded.
    #[error("No typemap loaded")]
    NoTypemapLoaded,

    /// Failed during Property Graph schema validation.
    #[error("Property Graph schema validation failed: {error}")]
    FailedPgschemaValidation { error: String },

    /// Errors related to parsing the typemap.
    #[error("Failed to parse typemap: {error}")]
    FailedParsingTypemap { error: String },

    /// No Property Graph schema validation results available.
    #[error("No Property Graph schema validation results available")]
    NoValidationResultsAvailable,

    /// Failed to serialize validation results to the specified format.
    #[error("Failed to serialize Property Graph schema validation results to {format}: {error}")]
    FailedSerializingValidationResults { format: String, error: String },
}

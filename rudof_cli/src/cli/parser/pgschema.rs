use crate::cli::parser::CommonArgsNoBackend;
use crate::cli::wrappers::{PgSchemaFormatCli, VizEngineCli};
use clap::Args;
use rudof_lib::formats::InputSpec;

/// Arguments for the `pgschema` command
#[derive(Debug, Clone, Args)]
pub struct PgschemaArgs {
    #[arg(
        short = 's',
        long = "schema",
        value_name = "INPUT",
        help = "Schema, FILE, URI or - for stdin. If omitted, shows the currently loaded schema"
    )]
    pub schema: Option<InputSpec>,

    #[arg(
        short = 'f',
        long = "format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "PGSchema format",
        default_value_t = PgSchemaFormatCli::PgSchemaC,
        value_enum
    )]
    pub schema_format: PgSchemaFormatCli,

    #[arg(
        long = "base",
        value_name = "IRI",
        help = "Base Schema (used to resolve relative IRIs in Schema)"
    )]
    pub base: Option<String>,

    #[arg(
        short = 'r',
        long = "result-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "Result schema format",
        default_value_t = PgSchemaFormatCli::PgSchemaC,
        value_enum
    )]
    pub result_schema_format: PgSchemaFormatCli,

    #[arg(
        long = "viz-engine",
        ignore_case = true,
        value_name = "ENGINE",
        help = "Visualization engine: plantuml or graphviz for svg and png, d3, cytoscape or jointjs for html [default: plantuml for svg and png, d3 for html]"
    )]
    pub viz_engine: Option<VizEngineCli>,

    #[arg(short = 't', value_name = "BOOL", help = "Show processing time", long = "show-time")]
    pub show_time: Option<bool>,

    #[arg(long = "show-schema", value_name = "BOOL", help = "Show schema")]
    pub show_schema: Option<bool>,

    #[command(flatten)]
    pub common: CommonArgsNoBackend,
}

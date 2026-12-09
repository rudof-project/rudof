use std::path::PathBuf;

use crate::cli::parser::CommonArgsAll;
use crate::cli::wrappers::{
    DataFormatCli, DataReaderModeCli, EndpointStrategyCli, ResultShExValidationFormatCli, ShExDetailsLayoutCli,
    ShExFormatCli, ShExValidationSortByModeCli, ShapeMapFormatCli,
};
use clap::Args;
use rudof_lib::formats::InputSpec;

/// Arguments for the `shex-validate` command
#[derive(Debug, Clone, Args)]
pub struct ShexValidateArgs {
    #[clap(value_parser = clap::value_parser!(InputSpec))]
    pub data: Vec<InputSpec>,

    #[arg(
        short = 's',
        long = "schema",
        value_name = "INPUT",
        help = "Schema file name, URI or - (for stdin). If omitted, reuses the currently loaded schema",
        conflicts_with = "compiled_schema"
    )]
    pub schema: Option<InputSpec>,

    #[arg(
        long = "compiled-schema",
        value_name = "FILE",
        help = "Precompiled ShEx SchemaIR cache file.",
        conflicts_with_all = ["schema", "schema_format", "base_schema", "external_resolvers"]
    )]
    pub compiled_schema: Option<InputSpec>,

    #[arg(
        long = "compile-to",
        value_name = "FILE",
        help = "Compile the ShEx schema and write the precompiled SchemaIR cache to FILE.",
        conflicts_with = "compiled_schema"
    )]
    pub compile_to: Option<PathBuf>,

    #[arg(
        short = 'f',
        long = "schema-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "ShEx Schema format",
        default_value_t = ShExFormatCli::ShExC
    )]
    pub schema_format: ShExFormatCli,

    #[arg(short = 'm', long = "shapemap", value_name = "INPUT", help = "ShapeMap")]
    pub shapemap: Option<InputSpec>,

    #[arg(
        long = "shapemap-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "ShapeMap format"
    )]
    pub shapemap_format: Option<ShapeMapFormatCli>,

    #[arg(short = 'n', long = "node", value_name = "NODE", help = "Node to validate")]
    pub node: Option<String>,

    #[arg(
        long = "sort_by",
        value_name = "SORT_MODE",
        ignore_case = true,
        help = "Sort result by (default = node)",
        default_value_t = ShExValidationSortByModeCli::Node,
        value_enum
    )]
    pub sort_by: ShExValidationSortByModeCli,

    #[arg(
        short = 'l',
        long = "shape-label",
        value_name = "LABEL",
        help = "shape label (default = START)",
        group = "node_shape"
    )]
    pub shape: Option<String>,

    #[arg(
        short = 't',
        long = "data-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "RDF Data format",
        default_value_t = DataFormatCli::Turtle
    )]
    pub data_format: DataFormatCli,

    #[arg(
        long = "base-schema",
        value_name = "IRI",
        help = "Base Schema (used to resolve relative IRIs in Schema)"
    )]
    pub base_schema: Option<String>,

    #[arg(
        long = "base-data",
        value_name = "IRI",
        help = "Base RDF Data IRI (used to resolve relative IRIs in RDF data)"
    )]
    pub base_data: Option<String>,

    #[arg(
        long = "reader-mode",
        value_name = "MODE",
        ignore_case = true,
        help = "RDF Reader mode",
        default_value_t = DataReaderModeCli::Strict,
        value_enum
    )]
    pub reader_mode: DataReaderModeCli,

    #[arg(
        short = 'r',
        long = "result-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "Output result format",
        default_value_t = ResultShExValidationFormatCli::Details
    )]
    pub result_format: ResultShExValidationFormatCli,

    #[arg(
        long = "details-layout",
        value_name = "LAYOUT",
        ignore_case = true,
        help = "Where the details result format writes the details of each result: \
                'below' (default) writes a summary in each row and the details below the table, \
                'table' writes all the details in the table",
        default_value_t = ShExDetailsLayoutCli::Below,
        value_enum
    )]
    pub details_layout: ShExDetailsLayoutCli,

    #[arg(long = "map-state", value_name = "FILE", help = "MapState file name")]
    pub map_state: Option<PathBuf>,

    #[arg(
        long = "max-steps",
        value_name = "NUMBER",
        help = "max steps to run during validation",
        default_value_t = 1000
    )]
    pub max_steps: usize,

    #[arg(
        long = "strategy",
        value_name = "STRATEGY",
        ignore_case = true,
        help = "How -e/--endpoint answers lookups: sparql (default) or dereference. \
                'dereference' fetches each entity IRI directly over HTTP instead of \
                querying the SPARQL service — useful for Wikibase endpoints like \
                Wikidata or MaRDI, where every entity is itself dereferenceable. \
                No effect without -e/--endpoint.",
        default_value_t = EndpointStrategyCli::Sparql
    )]
    pub strategy: EndpointStrategyCli,

    #[arg(
        long = "strict-iris",
        help = "Require <> brackets around IRIs (strict mode). By default bare http://… IRIs are accepted (lax mode)."
    )]
    pub strict_iris: bool,

    #[arg(
        long = "external-resolver",
        value_name = "SPEC",
        help = "External-shape resolver spec. Repeatable. Syntax: <kind>[:<arg>]. \
                Built-in kinds: 'reject-all', 'schema:<path>'. \
                Use --list-external-resolvers to enumerate.",
        action = clap::ArgAction::Append
    )]
    pub external_resolvers: Vec<String>,

    #[arg(
        long = "list-external-resolvers",
        help = "Print the available external-shape resolver kinds and exit"
    )]
    pub list_external_resolvers: bool,

    #[arg(
        long = "show-intermediate-results",
        help = "Print each (node, shape) result as soon as it's computed, instead of only the final report"
    )]
    pub show_intermediate_results: bool,

    #[arg(
        long = "statistics",
        help = "Show the number of triples that the validation reads, the number of distinct triples, and the number of valid and invalid triples"
    )]
    pub statistics: bool,

    #[arg(
        long = "visited",
        alias = "validated-graph",
        value_name = "FILE",
        help = "Write all the triples that the validation reads to FILE"
    )]
    pub visited: Option<PathBuf>,

    #[arg(
        long = "visited-format",
        alias = "validated-graph-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "RDF format of the --visited file",
        default_value_t = DataFormatCli::Turtle
    )]
    pub visited_format: DataFormatCli,

    #[arg(
        long = "valid",
        value_name = "FILE",
        help = "Write the valid subgraph to FILE: the triples that the conformant node/shape pairs match"
    )]
    pub valid: Option<PathBuf>,

    #[arg(
        long = "valid-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "RDF format of the --valid file",
        default_value_t = DataFormatCli::Turtle
    )]
    pub valid_format: DataFormatCli,

    #[arg(
        long = "invalid",
        value_name = "FILE",
        help = "Write the invalid subgraph to FILE: the triples that the validation reads and that are not valid"
    )]
    pub invalid: Option<PathBuf>,

    #[arg(
        long = "invalid-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "RDF format of the --invalid file",
        default_value_t = DataFormatCli::Turtle
    )]
    pub invalid_format: DataFormatCli,

    #[command(flatten)]
    pub common: CommonArgsAll,
}

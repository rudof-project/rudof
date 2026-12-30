use std::path::PathBuf;

use crate::cli::parser::CommonArgsAll;
use crate::cli::wrappers::{
    DataFormatCli, DataReaderModeCli, RecursionSemanticsCli, ResultValidationFormatCli, ShExDetailsLayoutCli,
    ShExFormatCli, ShaclValidationModeCli, ShapeMapFormatCli, ValidationModeCli, ValidationSortByModeCli,
};
use clap::Args;
use rudof_lib::formats::InputSpec;

/// Arguments for the `validate` command
#[derive(Debug, Clone, Args)]
pub struct ValidateArgs {
    #[clap(value_parser = clap::value_parser!(InputSpec))]
    pub data: Vec<InputSpec>,

    #[arg(short = 'M', long = "mode",
        value_name = "MODE",
        ignore_case = true,
        help = "Validation mode (ShEx or SHACL)",
        default_value_t = ValidationModeCli::ShEx
    )]
    pub validation_mode: ValidationModeCli,

    #[arg(
        short = 's',
        long = "schema",
        value_name = "INPUT",
        help = "Schema used for validatio, FILE, URI or - for stdin"
    )]
    pub schema: Option<InputSpec>,

    #[arg(
        short = 'f',
        long = "schema-format",
        ignore_case = true,
        value_name = "FORMAT",
        help = "Schema format",
        default_value_t = ShExFormatCli::ShExC
    )]
    pub schema_format: ShExFormatCli,

    #[arg(
        short = 'm',
        long = "shapemap",
        value_name = "INPUT",
        help = "ShapeMap used for validation, FILE, URI or - for stdin"
    )]
    pub shapemap: Option<InputSpec>,

    #[arg(
        long = "shapemap-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "ShapeMap format",
        default_value_t = ShapeMapFormatCli::Compact,
    )]
    pub shapemap_format: ShapeMapFormatCli,

    #[arg(long = "base-data", value_name = "IRI", help = "Base IRI for data")]
    pub base_data: Option<String>,

    #[arg(long = "base-schema", value_name = "IRI", help = "Base IRI for Schema")]
    pub base_schema: Option<String>,

    #[arg(
        long = "sort_by",
        value_name = "SORT_MODE",
        ignore_case = true,
        help = "Sort result by (default = node)",
        default_value_t = ValidationSortByModeCli::Node,
        value_enum
    )]
    pub sort_by: ValidationSortByModeCli,

    #[arg(short = 'n', long = "node", value_name = "NODE", help = "Node to validate")]
    pub node: Option<String>,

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
        value_name = "FORMAT",
        ignore_case = true,
        help = "RDF Data format (default = turtle)",
        default_value_t = DataFormatCli::Turtle
    )]
    pub data_format: DataFormatCli,

    #[arg(
        long = "max-steps",
        value_name = "NUMBER",
        help = "max steps to run during validation",
        default_value_t = 1000
    )]
    pub max_steps: usize,

    #[arg(
        short = 'S',
        long = "shacl-mode",
        value_name = "MODE",
        ignore_case = true,
        help = "SHACL validation mode (default = native)",
        default_value_t = ShaclValidationModeCli::Native,
        value_enum
    )]
    pub shacl_validation_mode: ShaclValidationModeCli,

    #[arg(
        long = "reader-mode",
        value_name = "MODE", help = "RDF Reader mode",
        ignore_case = true,
        default_value_t = DataReaderModeCli::Strict,
        value_enum
    )]
    pub reader_mode: DataReaderModeCli,

    #[arg(
        short = 'r',
        long = "result-format",
        ignore_case = true,
        value_name = "FORMAT", help = "Output result format, default = compact",
        default_value_t = ResultValidationFormatCli::Compact
    )]
    pub result_format: ResultValidationFormatCli,

    #[arg(
        long = "details-layout",
        value_name = "LAYOUT",
        ignore_case = true,
        help = "In ShEx mode, where the details result format writes the details of each result: \
                'below' (default) writes a summary in each row and the details below the table, \
                'table' writes all the details in the table",
        default_value_t = ShExDetailsLayoutCli::Below,
        value_enum
    )]
    pub details_layout: ShExDetailsLayoutCli,

    #[arg(long = "map-state", value_name = "FILE", help = "MapState file name")]
    pub map_state: Option<PathBuf>,

    #[arg(
        long = "show-intermediate-results",
        help = "Print each (node, shape) result as soon as it's computed, instead of only the final report"
    )]
    pub show_intermediate_results: bool,

    #[arg(
        long = "statistics",
        help = "Show the number of triples that the validation reads and the number of distinct triples. and the number of valid and invalid triples"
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

    #[arg(
        long = "no-errors",
        help = "SHACL only: don't retain violations in the validation report (default: violations are kept)"
    )]
    pub no_errors: bool,

    #[arg(
        long = "with-evidences",
        help = "SHACL only: also retain evidence for why (node, shape) pairs conform (default: not kept)"
    )]
    pub with_evidences: bool,

    #[arg(
        long = "evidences-shapes-only",
        help = "SHACL only, with --with-evidences: keep only the per-shape summary evidence, \
                dropping the finer per-constraint-component evidence (default: keep everything)"
    )]
    pub evidences_shapes_only: bool,

    #[arg(
        long = "recursion-semantics",
        value_name = "MODE",
        ignore_case = true,
        value_enum,
        help = "SHACL only: whether to accept a shapes graph with a recursive (cyclic) shape \
                reference, and how to resolve it: `lfp` (least fixed point, default) accepts it and assumes \
                a node caught in the cycle does NOT conform unless proven otherwise; `gfp` (greatest \
                fixed point) accepts it and assumes such a node DOES conform as long as that's \
                self-consistent; `none` rejects it outright"
    )]
    pub recursion_semantics: Option<RecursionSemanticsCli>,

    #[arg(
        long = "allow-service",
        value_name = "BOOL",
        help = "SHACL only: whether the SPARQL queries of the shapes can have SERVICE (default: true). \
                With `false`, shapes with SERVICE are an error and no query runs"
    )]
    pub allow_service: Option<bool>,

    #[command(flatten)]
    pub common: CommonArgsAll,
}

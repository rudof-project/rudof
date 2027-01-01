use crate::cli::parser::CommonArgsAll;
use crate::cli::wrappers::{DataFormatCli, DataReaderModeCli, PredicateNodesCli, ResultDataFormatCli, VizEngineCli};
use clap::Args;
use rudof_lib::formats::InputSpec;

/// Arguments for the `data` command
#[derive(Debug, Clone, Args)]
pub struct DataArgs {
    #[clap(value_parser = clap::value_parser!(InputSpec))]
    pub data: Vec<InputSpec>,

    #[arg(
        short = 'p',
        long = "prefix",
        value_name = "PREFIX-SOURCE",
        help = "Prefix source (can be a string, a path or an URL)",
        value_parser = clap::value_parser!(InputSpec)
    )]
    pub prefixes: Vec<InputSpec>,

    #[arg(
        short = 't',
        long = "data-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "RDF Data format",
        default_value_t = DataFormatCli::Turtle
    )]
    pub data_format: DataFormatCli,

    #[arg(short = 'b', long = "base", value_name = "IRI", help = "Base IRI")]
    pub base: Option<String>,

    /// RDF Reader mode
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
        ignore_case = true,
        value_name = "FORMAT",
        help = "Output result format",
        default_value_t = ResultDataFormatCli::Turtle
    )]
    pub result_format: ResultDataFormatCli,

    #[arg(
        long = "viz-engine",
        ignore_case = true,
        value_name = "ENGINE",
        help = "Visualization engine: plantuml or graphviz for svg and png, d3, cytoscape or jointjs for html [default: plantuml for svg and png, d3 for html]"
    )]
    pub viz_engine: Option<VizEngineCli>,

    #[arg(
        long = "predicate-nodes",
        ignore_case = true,
        value_name = "PREDICATES",
        help = "Predicates that are nodes in the diagrams of RDF graphs: none, all, or described (only the predicates that are also a subject or an object) [default: the config, else none]"
    )]
    pub predicate_nodes: Option<PredicateNodesCli>,

    #[command(flatten)]
    pub common: CommonArgsAll,
}

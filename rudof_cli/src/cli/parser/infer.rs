use crate::cli::parser::CommonArgsAll;
use crate::cli::wrappers::{
    DataFormatCli, DataReaderModeCli, InferenceStrategyCli, ResultRdfFormatCli, RulesFormatCli, ShaclFormatCli,
};
use clap::Args;
use rudof_lib::formats::InputSpec;

/// Arguments for the `infer` command
#[derive(Debug, Clone, Args)]
pub struct InferArgs {
    /// RDF data: files, URLs or - for stdin. If omitted, uses the data loaded in the session.
    #[clap(value_parser = clap::value_parser!(InputSpec))]
    pub data: Vec<InputSpec>,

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
        short = 'b',
        long = "base",
        value_name = "IRI",
        help = "Base IRI (used to resolve relative IRIs in RDF data)"
    )]
    pub base: Option<String>,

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
        short = 'R',
        long = "rules",
        value_name = "INPUT",
        help = "SPARQL 1.2 RL rules: FILE, URL or - for stdin. If omitted, reuses the rules loaded in the session"
    )]
    pub rules: Option<InputSpec>,

    #[arg(
        long = "rules-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "Rules format",
        default_value_t = RulesFormatCli::Srl
    )]
    pub rules_format: RulesFormatCli,

    #[arg(
        long = "rules-base",
        value_name = "IRI",
        help = "Base IRI for the relative IRIs of the rules, default = the location of the rules"
    )]
    pub rules_base: Option<String>,

    #[arg(
        long = "shacl",
        conflicts_with = "rules",
        help = "Run the SHACL 1.2 inference rules of the shapes loaded in the session. --shapes and --rule-set imply it"
    )]
    pub shacl: bool,

    #[arg(
        short = 's',
        long = "shapes",
        value_name = "INPUT",
        conflicts_with = "rules",
        help = "SHACL shapes graph with SHACL 1.2 inference rules: FILE, URL or - for stdin. Runs its rules instead of SPARQL 1.2 RL rules"
    )]
    pub shapes: Option<InputSpec>,

    #[arg(
        short = 'f',
        long = "shapes-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "Shapes graph format",
        default_value_t = ShaclFormatCli::Turtle
    )]
    pub shapes_format: ShaclFormatCli,

    #[arg(
        long = "rule-set",
        value_name = "IRI",
        conflicts_with = "rules",
        help = "Run only the SHACL rules of this rule set: an IRI or a prefixed name. Repeat it for more rule sets. Without --shapes, uses the shapes loaded in the session"
    )]
    pub rule_sets: Vec<String>,

    #[arg(
        long = "inference-strategy",
        alias = "strategy",
        value_name = "STRATEGY",
        ignore_case = true,
        help = "How the inferred triples are computed. All strategies give the same triples",
        default_value_t = InferenceStrategyCli::Naive
    )]
    pub strategy: InferenceStrategyCli,

    #[arg(
        short = 'r',
        long = "result-format",
        value_name = "FORMAT",
        ignore_case = true,
        help = "RDF format of the inferred triples, written to the output file or the terminal",
        default_value_t = ResultRdfFormatCli::Turtle
    )]
    pub result_format: ResultRdfFormatCli,

    #[arg(
        long = "result-endpoint",
        value_name = "URL",
        help = "Send the inferred triples to this SPARQL Update endpoint instead of writing them"
    )]
    pub result_endpoint: Option<String>,

    #[arg(
        long = "result-batch-size",
        value_name = "N",
        value_parser = clap::value_parser!(u64).range(1..),
        help = "Triples per INSERT DATA request to --result-endpoint. Blank nodes do not span requests",
        default_value_t = 1000
    )]
    pub result_batch_size: u64,

    #[command(flatten)]
    pub common: CommonArgsAll,
}

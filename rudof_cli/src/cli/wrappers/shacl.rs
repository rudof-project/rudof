use crate::cli_wrapper;
use clap::ValueEnum;
use rudof_lib::formats::ShaclFormat;
use shacl::validator::{FetchStrategy, RecursionSemantics};
use std::fmt::{Display, Formatter, Result};

cli_wrapper!(
    ShaclFormatCli,
    ShaclFormat,
    {
        Internal,
        Turtle,
        NTriples,
        RdfXml,
        TriG,
        N3,
        NQuads,
        JsonLd,
        Json,
        PlantUML,
        Svg,
        Png,
        Html,
    }
);

cli_wrapper!(
    RecursionSemanticsCli,
    RecursionSemantics,
    {
        None,
        #[value(alias = "cautious")]
        Lfp,
        #[value(alias = "brave")]
        Gfp,
    }
);

cli_wrapper!(
    FetchStrategyCli,
    FetchStrategy,
    {
        #[value(name = "on-demand")]
        OnDemand,
        #[value(name = "by-shape")]
        ByShape,
    }
);

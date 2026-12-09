use crate::cli_wrapper;
use clap::ValueEnum;
use rudof_lib::formats::{DataFormat, DataReaderMode, HtmlExtraction, ResultDataFormat};
use rudof_lib::types::SubgraphMode;
use std::fmt::{Display, Formatter, Result};

cli_wrapper!(
    DataReaderModeCli,
    DataReaderMode,
    {
        Lax,
        Strict
    }
);

cli_wrapper!(
    DataFormatCli,
    DataFormat,
    {
        Turtle,
        NTriples,
        RdfXml,
        TriG,
        N3,
        NQuads,
        JsonLd,
        Pg,
        Html
    }
);

cli_wrapper!(
    HtmlExtractionCli,
    HtmlExtraction,
    {
        Microdata,
        Rdfa,
        JsonLd,
        Any
    }
);

cli_wrapper!(
    ResultDataFormatCli,
    ResultDataFormat,
    {
        Turtle,
        NTriples,
        JsonLd,
        RdfXml,
        TriG,
        N3,
        NQuads,
        Compact,
        Json,
        PlantUML,
        Svg,
        Png,
        Html,
    }
);

cli_wrapper!(
    SubgraphModeCli,
    SubgraphMode,
    {
        Injective,
        Homomorphic,
        Entailment
    }
);

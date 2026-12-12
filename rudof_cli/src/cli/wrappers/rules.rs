use crate::cli_wrapper;
use clap::ValueEnum;
use rudof_lib::formats::{InferenceStrategy, ResultDataFormat, RulesFormat};
use std::fmt::{Display, Formatter, Result};

cli_wrapper!(RulesFormatCli, RulesFormat, { Srl });

cli_wrapper!(InferenceStrategyCli, InferenceStrategy, { Naive });

// The RDF formats of `ResultDataFormat`: the inferred triples are RDF.
cli_wrapper!(
    ResultRdfFormatCli,
    ResultDataFormat,
    {
        Turtle,
        NTriples,
        JsonLd,
        RdfXml,
        TriG,
        N3,
        NQuads
    }
);

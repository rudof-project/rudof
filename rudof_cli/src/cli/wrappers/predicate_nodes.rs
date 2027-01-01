use crate::cli_wrapper;
use clap::ValueEnum;
use rudof_lib::formats::PredicateNodes;
use std::fmt::{Display, Formatter, Result};

cli_wrapper!(
    PredicateNodesCli,
    PredicateNodes,
    {
        None,
        All,
        Described
    }
);

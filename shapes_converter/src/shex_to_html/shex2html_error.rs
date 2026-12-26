use std::{
    io::{self, BufWriter, IntoInnerError},
    string::FromUtf8Error,
};

use rudof_viz::RenderError;
use thiserror::Error;

use crate::ShEx2UmlError;

#[derive(Error, Debug)]
pub enum ShEx2HtmlError {
    #[error(transparent)]
    RenderError {
        #[from]
        err: RenderError,
    },

    #[error(transparent)]
    MiniNinjaError {
        #[from]
        err: minijinja::Error,
    },

    #[error(transparent)]
    IOError {
        #[from]
        err: io::Error,
    },

    #[error(transparent)]
    UTF8Error {
        #[from]
        err: FromUtf8Error,
    },

    #[error(transparent)]
    IntoInnerError {
        #[from]
        err: IntoInnerError<BufWriter<Vec<u8>>>,
    },

    #[error(transparent)]
    ShEx2UmlError {
        #[from]
        err: ShEx2UmlError,
    },

    #[error("Error creating landing page at: {name}, error: {error}")]
    ErrorCreatingLandingPage { name: String, error: io::Error },

    #[error("Error creating shapes file at: {name}, error: {error}")]
    ErrorCreatingShapesFile { name: String, error: io::Error },
}

use rudof_viz::RenderError;
use std::io;
use thiserror::Error;

/// Errors of the property graph visualizer.
#[derive(Error, Debug)]
pub enum PgVisualizerError {
    #[error(transparent)]
    IOError {
        #[from]
        err: io::Error,
    },

    #[error(transparent)]
    RenderError {
        #[from]
        err: RenderError,
    },
}

use rudof_viz::RenderError;
use std::io;
use thiserror::Error;

/// Errors of the SHACL visualizer.
#[derive(Error, Debug)]
pub enum ShaclVisualizerError {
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

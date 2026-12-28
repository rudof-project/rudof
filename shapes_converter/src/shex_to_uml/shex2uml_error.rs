use rudof_viz::RenderError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ShEx2UmlError {
    #[error(transparent)]
    RenderError {
        #[from]
        err: RenderError,
    },
}

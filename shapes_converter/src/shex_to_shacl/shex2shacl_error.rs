use coshamo::CoShaMoError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ShEx2ShaclError {
    #[error("ShEx2Shacl error: {0}")]
    CoShaMo(#[from] CoShaMoError),
}

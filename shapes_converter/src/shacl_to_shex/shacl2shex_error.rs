use coshamo::CoShaMoError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Shacl2ShExError {
    #[error("Shacl2ShEx error: {0}")]
    CoShaMo(#[from] CoShaMoError),
}

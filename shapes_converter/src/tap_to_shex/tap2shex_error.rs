use coshamo::CoShaMoError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Tap2ShExError {
    #[error("Tap2ShEx error: {0}")]
    CoShaMo(#[from] CoShaMoError),
}

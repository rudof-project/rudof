use coshamo::{CoShaMo, ConversionOptions, ShEx2CoShaMo};
use rudof_iri::IriS;
use shex_ast::{Schema, ShExParser};

pub(crate) fn parse(shex: &str) -> Schema {
    ShExParser::parse(shex, None, &IriS::new_unchecked("http://example.org/")).unwrap()
}

/// The model of a ShEx schema for a diagram.
pub(crate) fn outline(shex: &str) -> CoShaMo {
    let options = ConversionOptions::new().with_outline(true);
    ShEx2CoShaMo::new(options).convert(&parse(shex)).unwrap()
}

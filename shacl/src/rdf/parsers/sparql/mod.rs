mod basic;
mod prefixes;

pub(crate) use basic::basic_sparql;
pub(crate) use prefixes::{collect_prefixes, prefix_sources, prefixes, prefixes_of};

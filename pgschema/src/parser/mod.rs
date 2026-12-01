// Parser for simple Property Graphs
#[allow(unused_qualifications, clippy::unseparated_literal_suffix, clippy::match_same_arms)]
pub mod pg;

pub mod pg_actions;

pub mod pg_builder;

// Parser for property graph schemas
#[allow(unused_qualifications, clippy::unseparated_literal_suffix, clippy::match_same_arms)]
pub mod pgs;

pub mod pgs_actions;

// Builder created for property graph schemas
pub mod pgs_builder;

// Parser for type maps associations
#[allow(unused_qualifications, clippy::unseparated_literal_suffix, clippy::match_same_arms)]
pub mod map;

pub mod map_actions;

pub mod map_builder;

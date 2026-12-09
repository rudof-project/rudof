// Parser for simple Property Graphs
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
rustemo::rustemo_mod!(pub pg, "/src/parser");

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
rustemo::rustemo_mod!(pub pg_actions, "/src/parser");

pub mod pg_builder;

// Parser for property graph schemas
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
rustemo::rustemo_mod!(pub pgs, "/src/parser");

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
rustemo::rustemo_mod!(pub pgs_actions, "/src/parser");

// Builder created for property graph schemas
pub mod pgs_builder;

// Parser for type maps associations
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
rustemo::rustemo_mod!(pub map, "/src/parser");

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
rustemo::rustemo_mod!(pub map_actions, "/src/parser");

pub mod map_builder;

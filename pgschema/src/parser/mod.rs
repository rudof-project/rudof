// Parser for simple Property Graphs
rustemo::rustemo_mod!(#[rustfmt::skip] #[allow(clippy::all, clippy::pedantic, clippy::nursery)] pub pg, "/src/parser");

rustemo::rustemo_mod!(#[rustfmt::skip] #[allow(clippy::all, clippy::pedantic, clippy::nursery)] pub pg_actions, "/src/parser");

pub mod pg_builder;

// Parser for property graph schemas
rustemo::rustemo_mod!(#[rustfmt::skip] #[allow(clippy::all, clippy::pedantic, clippy::nursery)] pub pgs, "/src/parser");

rustemo::rustemo_mod!(#[rustfmt::skip] #[allow(clippy::all, clippy::pedantic, clippy::nursery)] pub pgs_actions, "/src/parser");

// Builder created for property graph schemas
pub mod pgs_builder;

// Parser for type maps associations
rustemo::rustemo_mod!(#[rustfmt::skip] #[allow(clippy::all, clippy::pedantic, clippy::nursery)] pub map, "/src/parser");

rustemo::rustemo_mod!(#[rustfmt::skip] #[allow(clippy::all, clippy::pedantic, clippy::nursery)] pub map_actions, "/src/parser");

pub mod map_builder;

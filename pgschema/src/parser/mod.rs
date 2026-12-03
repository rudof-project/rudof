// Parser for simple Property Graphs
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
pub mod pg;

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
pub mod pg_actions;

pub mod pg_builder;

// Parser for property graph schemas
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
pub mod pgs;

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
pub mod pgs_actions;

// Builder created for property graph schemas
pub mod pgs_builder;

// Parser for type maps associations
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
pub mod map;

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery)]
pub mod map_actions;

pub mod map_builder;

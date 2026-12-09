#[cfg(not(target_family = "wasm"))]
pub mod corpus;
#[cfg(not(target_family = "wasm"))]
pub mod generate;
#[cfg(not(target_family = "wasm"))]
pub mod pipeline;

/// True when `cargo codspeed build` compiled the benchmarks. CodSpeed runs them under Valgrind,
/// many times slower than native, so the benchmarks skip their largest cases there.
pub const CODSPEED: bool = cfg!(codspeed);

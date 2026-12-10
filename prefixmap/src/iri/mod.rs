pub mod deref_iri;
pub mod iri_ref;

#[cfg(test)]
#[cfg(not(target_family = "wasm"))]
mod test;
mod visitor;

pub use deref_iri::DerefIri;
pub use iri_ref::IriRef;

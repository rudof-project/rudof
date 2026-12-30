mod infer_shacl;
mod load_shacl_schema;
mod loaded_shapes;
mod reset_shacl_schema;
mod reset_shacl_validation;
mod serialize_shacl_schema;
mod serialize_shacl_validation_results;
mod validate_shacl;

pub use infer_shacl::{infer_shacl, serialize_shacl_inference};
pub use load_shacl_schema::load_shacl_schema;
#[cfg(feature = "comparison")]
pub(crate) use load_shacl_schema::read_shacl_only;
pub(crate) use loaded_shapes::LoadedShapes;
pub use reset_shacl_schema::reset_shacl_schema;
pub use reset_shacl_validation::reset_shacl_validation;
pub use serialize_shacl_schema::serialize_shacl_schema;
pub use serialize_shacl_validation_results::serialize_shacl_validation_results;
pub use validate_shacl::{ShaclSinks, validate_shacl, validate_shacl_with};

#[cfg(test)]
mod tests {
    mod infer_shacl_tests;
    mod load_shacl_schema_tests;
    mod validate_shacl_tests;
    mod visualize_shacl_schema_tests;
}

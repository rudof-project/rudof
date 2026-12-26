mod add_node_shape_to_shapemap;
mod check_shex_schema;
mod compile_shex_schema_to_file;
mod evaluate_shex_path;
mod load_shapemap;
mod load_shex_schema;
mod load_shex_schema_precompiled;
mod reset_shapemap;
mod reset_shex;
mod reset_shex_schema;
mod serialize_shapemap;
mod serialize_shex_schema;
mod serialize_shex_validation_results;
mod validate_shex;

pub use add_node_shape_to_shapemap::add_node_shape_to_shapemap;
pub use check_shex_schema::check_shex_schema;
pub use compile_shex_schema_to_file::compile_shex_schema_to_file;
pub use evaluate_shex_path::evaluate_shex_path;
pub use load_shapemap::load_shapemap;
#[cfg(feature = "conversion")]
pub(crate) use load_shapemap::read_shapemap_compact;
pub use load_shex_schema::load_shex_schema;
pub use load_shex_schema_precompiled::load_shex_schema_precompiled;
pub use reset_shapemap::reset_shapemap;
pub use reset_shex::reset_shex;
pub use reset_shex_schema::reset_shex_schema;
pub use serialize_shapemap::serialize_shapemap;
pub use serialize_shex_schema::serialize_shex_schema;
pub use serialize_shex_validation_results::serialize_shex_validation_results;
pub use validate_shex::validate_shex;

#[cfg(test)]
mod tests {
    mod binary_format_tests;
    mod check_shex_schema_tests;
    mod evaluate_shex_path_tests;
    mod load_shapemap_tests;
    mod load_shex_schema_precompiled_tests;
    mod load_shex_schema_tests;
    mod validate_shex_tests;
}

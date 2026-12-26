pub mod comparator_config;
pub mod comparator_error;
pub mod compare_schema_format;
pub mod compare_schema_mode;
pub mod coshamo_converter;
pub mod shaco;
pub use comparator_config::*;
pub use comparator_error::*;
pub use compare_schema_format::*;
pub use compare_schema_mode::*;
pub use coshamo_converter::*;
pub use shaco::*;

/// The shape that [`CoShaMoConverter`] returns and [`ShaCo::compare`] compares.
pub use coshamo::Shape;

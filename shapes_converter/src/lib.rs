//! Shapes converter
//!
//!
pub mod converter_config;
pub mod landing_html_template;
pub mod service_to_mie;
pub mod shacl_to_shex;
pub mod shex_to_html;
pub mod shex_to_shacl;
pub mod shex_to_sparql;
pub mod shex_to_uml;
pub mod tap_to_shex;
pub mod targets_shapemap;

pub use crate::converter_config::*;
pub use crate::service_to_mie::service2mie::*;
pub use crate::shacl_to_shex::shacl2shex::*;
pub use crate::shacl_to_shex::shacl2shex_config::*;
pub use crate::shacl_to_shex::shacl2shex_error::*;
pub use crate::shex_to_html::coshamo2html::*;
pub use crate::shex_to_html::shex2html::*;
pub use crate::shex_to_html::shex2html_config::*;
pub use crate::shex_to_html::shex2html_error::*;
pub use crate::shex_to_shacl::shex2shacl::*;
pub use crate::shex_to_shacl::shex2shacl_error::*;
pub use crate::shex_to_sparql::coshamo2sparql::*;
pub use crate::shex_to_sparql::shex2sparql::*;
pub use crate::shex_to_sparql::shex2sparql_config::*;
pub use crate::shex_to_sparql::shex2sparql_error::*;
pub use crate::shex_to_uml::coshamo2uml::CoShaMo2Uml;
pub use crate::shex_to_uml::shex2uml::*;
pub use crate::shex_to_uml::shex2uml_config::*;
pub use crate::shex_to_uml::shex2uml_error::*;
pub use crate::tap_to_shex::tap2shex::*;
pub use crate::tap_to_shex::tap2shex_config::*;
pub use crate::tap_to_shex::tap2shex_error::*;
pub use crate::targets_shapemap::shapemap2targets::*;
pub use crate::targets_shapemap::targets_shapemap_error::*;
pub use crate::targets_shapemap::targets2shapemap::*;

pub const DEFAULT_REPLACE_IRI_BY_LABEL: bool = true;

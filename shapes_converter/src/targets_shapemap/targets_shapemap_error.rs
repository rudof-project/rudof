use thiserror::Error;

/// Errors of the conversions between SHACL targets and ShEx shape maps.
#[derive(Error, Debug)]
pub enum TargetsShapeMapError {
    #[error("Cannot convert the target {target} of {shape} to a shape map")]
    UnsupportedTarget { target: String, shape: String },

    #[error("Cannot convert the node selector {selector} of a shape map to a SHACL target")]
    UnsupportedNodeSelector { selector: String },

    #[error("The shape map has the shape {shape}, which is not in the SHACL shapes graph")]
    ShapeNotFound { shape: String },

    #[error("The shape map uses START, but the ShEx schema has no start shape with a label")]
    NoStartLabel,

    #[error("Cannot resolve {name}: {error}")]
    UnresolvedName { name: String, error: String },
}

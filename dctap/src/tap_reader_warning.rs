use thiserror::Error;

#[derive(Error, Debug)]

pub enum TapReaderWarning {
    #[error("Empty property with fields found at line: {line}")]
    EmptyProperty { line: u64 },

    #[error("Extends label found: {label} without extends ID at line {line}")]
    ExtendsLabelWithoutExtendsId { label: String, line: u64 },

    #[error("Unknown value constraint type {value} at line {line}. The value constraint is ignored")]
    UnknownValueConstraintType { value: String, line: u64 },
}

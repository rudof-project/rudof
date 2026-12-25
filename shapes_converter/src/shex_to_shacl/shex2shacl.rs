use super::ShEx2ShaclError;
use coshamo::{ConversionOptions, ShEx2CoShaMo, coshamo2shacl};
use shacl::ir::IRSchema;
use shex_ast::Schema as ShExSchema;

/// Converts ShEx schemas to SHACL through the common model of the `coshamo` crate.
///
/// ShEx schemas do not select the nodes to validate, so the SHACL shapes have no targets.
#[derive(Clone, Debug, Default)]
pub struct ShEx2Shacl;

impl ShEx2Shacl {
    pub fn new() -> Self {
        ShEx2Shacl
    }

    /// It skips `start` and annotations. Other features that it cannot convert are errors.
    pub fn convert(&self, schema: &ShExSchema) -> Result<IRSchema, ShEx2ShaclError> {
        let options = ConversionOptions::new().with_conformance_only(true);
        let coshamo = ShEx2CoShaMo::new(options).convert(schema)?;
        Ok(coshamo2shacl(&coshamo)?)
    }
}

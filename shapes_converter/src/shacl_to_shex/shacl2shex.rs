use super::{Shacl2ShExConfig, Shacl2ShExError};
use coshamo::{CoShaMo2ShEx, ConversionOptions, Shacl2CoShaMo};
use rudof_iri::iri;
use shacl::ir::IRSchema;
use shex_ast::Schema as ShExSchema;

/// Converts SHACL shapes graphs to ShEx through the common model of the `coshamo` crate.
pub struct Shacl2ShEx {
    config: Shacl2ShExConfig,
    current_shex: ShExSchema,
}

impl Shacl2ShEx {
    pub fn new(config: &Shacl2ShExConfig) -> Shacl2ShEx {
        Shacl2ShEx {
            config: config.clone(),
            current_shex: ShExSchema::new(&iri!("http://default/")),
        }
    }

    pub fn current_shex(&self) -> &ShExSchema {
        &self.current_shex
    }

    /// It skips what does not change which nodes conform to a shape, such as targets and messages.
    /// Other features that it cannot convert are errors.
    pub fn convert(&mut self, schema: &IRSchema) -> Result<(), Shacl2ShExError> {
        let options = ConversionOptions::new().with_conformance_only(true);
        let coshamo = Shacl2CoShaMo::new(options).convert(schema)?;
        self.current_shex = CoShaMo2ShEx::new()
            .with_target_class_constraints(self.config.add_target_class())
            .convert(&coshamo)?;
        Ok(())
    }
}

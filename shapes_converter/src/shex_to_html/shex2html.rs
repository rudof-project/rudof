use super::coshamo2html::CoShaMo2Html;
use super::{HtmlSchema, ShEx2HtmlConfig, ShEx2HtmlError};
use coshamo::{ConversionOptions, ShEx2CoShaMo};
use rudof_viz::VizConfig;
use shex_ast::Schema;
use std::path::Path;

/// Converts ShEx schemas to HTML pages through [`CoShaMo`](coshamo::CoShaMo).
pub struct ShEx2Html {
    converter: CoShaMo2Html,
}

impl ShEx2Html {
    pub fn new(config: ShEx2HtmlConfig) -> ShEx2Html {
        ShEx2Html {
            converter: CoShaMo2Html::new(config),
        }
    }

    /// Sets how the embedded diagrams look.
    #[must_use]
    pub fn with_viz_config(mut self, viz_config: VizConfig) -> Self {
        self.converter = self.converter.with_viz_config(viz_config);
        self
    }

    pub fn current_html(&self) -> &HtmlSchema {
        self.converter.current_html()
    }

    /// It skips what the model does not have, such as semantic actions.
    pub fn convert(&mut self, shex: &Schema) -> Result<(), ShEx2HtmlError> {
        let options = ConversionOptions::new().with_outline(true);
        let coshamo = ShEx2CoShaMo::new(options).convert(shex)?;
        self.converter.convert(&coshamo)
    }

    /// Same as [`CoShaMo2Html::export_schema`].
    pub fn export_schema<P: AsRef<Path>>(&self, path: P) -> Result<(), ShEx2HtmlError> {
        self.converter.export_schema(path)
    }
}

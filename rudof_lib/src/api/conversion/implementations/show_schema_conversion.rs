use crate::{
    Result, Rudof,
    api::{
        shacl::implementations::{load_shacl_schema, serialize_shacl_schema},
        shex::implementations::{load_shex_schema, read_shapemap_compact, serialize_shapemap, serialize_shex_schema},
    },
    errors::{ConversionError, RudofError, ShExError, ShaclError},
    formats::{
        ConversionFormat, ConversionMode, DataReaderMode, InputSpec, ResultConversionFormat, ResultConversionMode,
        ShExFormat,
    },
    utils::get_base_iri,
};
use coshamo::{CoShaMo, CoShaMo2ShEx, ConversionOptions, ShEx2CoShaMo, Shacl2CoShaMo, ShapeLabel, coshamo2shacl};
use prefixmap::PrefixMap;
use rudof_viz::{DiagramScope, ImageFormat, VizEngine, read_plantuml};
use shacl::ir::IRSchema;
use shapes_converter::{CoShaMo2Html, CoShaMo2Sparql, CoShaMo2Uml, ShapeMap2Targets, Targets2ShapeMap, Uml2CoShaMo};
use shex_ast::{Schema as ShExSchema, ShapeMapParser};
use std::{
    fmt::Display,
    io::{self, Read},
    path::{Path, PathBuf},
};
#[cfg(feature = "dctap")]
use {
    crate::{
        api::dctap::implementations::{load_dctap, serialize_dctap},
        errors::DCTapError,
    },
    coshamo::coshamo2dctap,
};
#[cfg(feature = "rdf-config")]
use {
    crate::{
        api::rdf_config::implementations::load_rdf_config,
        errors::{InputSpecError, RdfConfigError},
        formats::{RdfConfigFormat, UrlSpec},
    },
    coshamo::{RdfConfig2CoShaMo, coshamo2rdf_config},
    rdf_config::RdfConfigModel,
    tracing::debug,
};

#[expect(clippy::too_many_arguments)]
pub fn show_schema_conversion<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_mode: &ConversionMode,
    output_mode: &ResultConversionMode,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    show_time: Option<bool>,
    templates_folder: Option<&Path>,
    output_folder: Option<&Path>,
    viz_engine: Option<&VizEngine>,
    shapemap: Option<&InputSpec>,
    writer: &mut W,
) -> Result<()> {
    if shapemap.is_some() && (*input_mode, *output_mode) != (ConversionMode::ShEx, ResultConversionMode::Shacl) {
        return Err(ConversionError::UnusedShapeMap {
            input_mode: input_mode.to_string(),
            output_mode: output_mode.to_string(),
        }
        .into());
    }
    let mut conversion = Conversion {
        rudof,
        base,
        reader_mode,
        input_mode: *input_mode,
        output_mode: *output_mode,
        input_format: *input_format,
        output_format: *output_format,
        shape,
        show_time,
        templates_folder,
        output_folder,
        viz_engine: viz_engine.copied(),
        shapemap,
    };
    conversion.run(schema, writer)
}

/// One conversion. The input is read into [`CoShaMo`], and the output is written from it, except
/// if both have the same language or if the model does not have what the output needs.
struct Conversion<'a> {
    rudof: &'a mut Rudof,
    base: Option<&'a str>,
    reader_mode: Option<&'a DataReaderMode>,
    input_mode: ConversionMode,
    output_mode: ResultConversionMode,
    input_format: ConversionFormat,
    output_format: ResultConversionFormat,
    shape: Option<&'a str>,
    show_time: Option<bool>,
    templates_folder: Option<&'a Path>,
    output_folder: Option<&'a Path>,
    viz_engine: Option<VizEngine>,
    shapemap: Option<&'a InputSpec>,
}

impl Conversion<'_> {
    fn run<W: io::Write>(&mut self, schema: &InputSpec, writer: &mut W) -> Result<()> {
        use {ConversionMode as From, ResultConversionMode as To};

        // These languages do not select nodes
        if self.output_mode == To::ShapeMap && matches!(self.input_mode, From::ShEx | From::Dctap) {
            return Err(self.unsupported());
        }
        match (self.input_mode, self.output_mode) {
            (From::ShEx, To::ShEx) => {
                self.load_shex(schema)?;
                self.write_loaded_shex(writer)
            },
            (From::Shacl, To::Shacl) => {
                self.load_shacl(schema)?;
                self.write_loaded_shacl(writer)
            },
            (From::Shacl, To::ShapeMap) => {
                self.load_shacl(schema)?;
                self.write_shapemap(writer)
            },
            #[cfg(feature = "dctap")]
            (From::Dctap, To::Dctap) => {
                load_dctap(self.rudof, schema, Some(&self.input_format.try_into()?))?;
                serialize_dctap(self.rudof, Some(&self.output_format.try_into()?), writer)
            },
            #[cfg(feature = "rdf-config")]
            (From::RdfConfig, To::RdfConfig) => {
                let config = self.load_rdf_config(schema)?;
                self.write_rdf_config(config, writer)
            },
            _ => {
                let coshamo = self.read_coshamo(schema)?;
                self.write_coshamo(&coshamo, writer)
            },
        }
    }

    fn read_text(&self, schema: &InputSpec, name: &str) -> Result<String> {
        let mut text = String::new();
        schema
            .open_read(None, name)
            .map_err(|e| ConversionError::DataSourceSpec { message: e.to_string() })?
            .read_to_string(&mut text)
            .map_err(|e| self.failed(e))?;
        Ok(text)
    }

    fn read_coshamo(&mut self, schema: &InputSpec) -> Result<CoShaMo> {
        // These outputs are not schemas, so they do not need all the features
        let is_view = matches!(
            self.output_mode,
            ResultConversionMode::Uml | ResultConversionMode::Html | ResultConversionMode::Sparql
        );
        let options = ConversionOptions::new()
            .with_conformance_only(true)
            .with_outline(is_view);
        let coshamo = match self.input_mode {
            ConversionMode::CoShaMo => {
                if self.input_format != ConversionFormat::Yaml {
                    return Err(ConversionError::UnsupportedConversionToCoShaMo {
                        format: self.input_format.to_string(),
                    }
                    .into());
                }
                CoShaMo::from_yaml(&self.read_text(schema, "CoShaMo model")?)
            },
            ConversionMode::Uml => {
                if self.input_format != ConversionFormat::PlantUML {
                    return Err(ConversionError::UnsupportedConversionToUml {
                        format: self.input_format.to_string(),
                    }
                    .into());
                }
                let diagram = read_plantuml(&self.read_text(schema, "UML diagram")?).map_err(|e| self.failed(e))?;
                return Uml2CoShaMo::new().convert(&diagram).map_err(|e| self.failed(e));
            },
            ConversionMode::ShEx => {
                self.load_shex(schema)?;
                ShEx2CoShaMo::new(options).convert(self.shex()?)
            },
            ConversionMode::Shacl => {
                self.load_shacl(schema)?;
                Shacl2CoShaMo::new(options).convert(self.shacl()?)
            },
            #[cfg(feature = "dctap")]
            ConversionMode::Dctap => {
                load_dctap(self.rudof, schema, Some(&self.input_format.try_into()?))?;
                let dctap = self.rudof.dctap.as_ref().ok_or(DCTapError::NoDCTapLoaded)?;
                self.rudof.config.tap2shex().to_coshamo_converter().convert(dctap)
            },
            #[cfg(not(feature = "dctap"))]
            ConversionMode::Dctap => return Err(self.unsupported()),
            #[cfg(feature = "rdf-config")]
            ConversionMode::RdfConfig => {
                let config = self.load_rdf_config(schema)?;
                let base = get_base_iri(self.rudof, self.base)?;
                let converter = RdfConfig2CoShaMo::new(options).with_base(Some(base));
                return converter.convert(&config).map_err(|e| {
                    let hint = if config.prefixes().is_empty() {
                        ". The model has no prefixes. Put the file prefix.yaml in the same folder, or add the prefixes as a second YAML document"
                    } else {
                        ""
                    };
                    self.failed(format!("{e}{hint}"))
                });
            },
            #[cfg(not(feature = "rdf-config"))]
            ConversionMode::RdfConfig => return Err(self.unsupported()),
        };
        coshamo.map_err(|e| self.failed(e))
    }

    /// Writes the model. The result also replaces the schema of its language that is loaded.
    fn write_coshamo<W: io::Write>(&mut self, coshamo: &CoShaMo, writer: &mut W) -> Result<()> {
        match self.output_mode {
            ResultConversionMode::CoShaMo => {
                if !matches!(
                    self.output_format,
                    ResultConversionFormat::Default | ResultConversionFormat::Yaml
                ) {
                    return Err(ConversionError::UnsupportedResultConversionFormatToCoShaMo {
                        format: self.output_format.to_string(),
                    }
                    .into());
                }
                write!(writer, "{}", coshamo.to_yaml()).map_err(|e| self.failed(e))
            },
            ResultConversionMode::ShEx => {
                let schema = self.coshamo2shex(coshamo)?;
                load_shex_schema(
                    self.rudof,
                    &InputSpec::Str(schema.to_string()),
                    Some(&ShExFormat::ShExJ),
                    self.base,
                    self.reader_mode,
                )?;
                self.write_loaded_shex(writer)
            },
            ResultConversionMode::Shacl | ResultConversionMode::ShapeMap => {
                let mut shapes = coshamo2shacl(coshamo).map_err(|e| self.failed(e))?;
                if let Some(shapemap) = self.shapemap {
                    let schema = self.shex()?;
                    let base = get_base_iri(self.rudof, self.base)?;
                    let prefixmap = schema.prefixmap().unwrap_or_default();
                    let shapemap = read_shapemap_compact(shapemap, prefixmap.clone(), prefixmap, base.clone(), base)?;
                    ShapeMap2Targets::new()
                        .add_targets(&mut shapes, &shapemap, schema)
                        .map_err(|e| self.failed(e))?;
                }
                self.rudof.shacl_shapes = Some(shapes.into());
                if self.output_mode == ResultConversionMode::ShapeMap {
                    self.write_shapemap(writer)
                } else {
                    self.write_loaded_shacl(writer)
                }
            },
            ResultConversionMode::Uml => self.write_uml(coshamo, writer),
            ResultConversionMode::Html => self.write_html(coshamo),
            ResultConversionMode::Sparql => self.write_sparql(coshamo, writer),
            #[cfg(feature = "dctap")]
            ResultConversionMode::Dctap => {
                self.rudof.dctap = Some(coshamo2dctap(coshamo).map_err(|e| self.failed(e))?);
                serialize_dctap(self.rudof, Some(&self.output_format.try_into()?), writer)
            },
            #[cfg(not(feature = "dctap"))]
            ResultConversionMode::Dctap => Err(self.unsupported()),
            #[cfg(feature = "rdf-config")]
            ResultConversionMode::RdfConfig => {
                let config = coshamo2rdf_config(coshamo).map_err(|e| self.failed(e))?;
                self.write_rdf_config(config, writer)
            },
            #[cfg(not(feature = "rdf-config"))]
            ResultConversionMode::RdfConfig => Err(self.unsupported()),
        }
    }

    fn coshamo2shex(&self, coshamo: &CoShaMo) -> Result<ShExSchema> {
        CoShaMo2ShEx::new()
            .with_target_class_constraints(self.rudof.config.shacl2shex().add_target_class())
            .convert(coshamo)
            .map_err(|e| self.failed(e))
    }

    fn load_shex(&mut self, schema: &InputSpec) -> Result<()> {
        let format = self.input_format.try_into()?;
        load_shex_schema(self.rudof, schema, Some(&format), self.base, self.reader_mode)
    }

    fn load_shacl(&mut self, schema: &InputSpec) -> Result<()> {
        let format = self.input_format.try_into()?;
        load_shacl_schema(self.rudof, Some(schema), Some(&format), self.base, self.reader_mode)
    }

    /// Reads the model, and the prefixes of the file `prefix.yaml` in the same folder.
    #[cfg(feature = "rdf-config")]
    fn load_rdf_config(&mut self, schema: &InputSpec) -> Result<RdfConfigModel> {
        if self.input_format != ConversionFormat::Yaml {
            return Err(ConversionError::UnsupportedConversionToRdfConfig {
                format: self.input_format.to_string(),
            }
            .into());
        }
        load_rdf_config(self.rudof, schema, Some(&RdfConfigFormat::Yaml))?;
        let config = self.rudof.rdf_config.clone().ok_or(RdfConfigError::NoRdfConfigLoaded)?;
        if !config.prefixes().is_empty() {
            return Ok(config);
        }
        let config = match schema {
            InputSpec::Path(path) => {
                let path = path.with_file_name("prefix.yaml");
                if !path.exists() {
                    return Ok(config);
                }
                let prefixes = std::fs::read_to_string(&path)
                    .map_err(|e| self.failed(format!("Cannot read {}: {e}", path.display())))?;
                config.with_prefixes(&prefixes).map_err(|e| self.failed(e))?
            },
            InputSpec::Url(url) => match read_sibling(url, "prefix.yaml") {
                // The server can return a page for a file that does not exist
                Ok(prefixes) => config.clone().with_prefixes(&prefixes).unwrap_or(config),
                Err(e) => {
                    debug!("There are no prefixes for {url}: {e}");
                    config
                },
            },
            InputSpec::Stdin | InputSpec::Str(_) => config,
        };
        self.rudof.rdf_config = Some(config.clone());
        Ok(config)
    }

    /// Writes `model.yaml` and `prefix.yaml` if there is an output folder, or both as one text.
    #[cfg(feature = "rdf-config")]
    fn write_rdf_config<W: io::Write>(&mut self, config: RdfConfigModel, writer: &mut W) -> Result<()> {
        if !matches!(
            self.output_format,
            ResultConversionFormat::Default | ResultConversionFormat::Yaml
        ) {
            return Err(ConversionError::UnsupportedResultConversionFormatToRdfConfig {
                format: self.output_format.to_string(),
            }
            .into());
        }
        if let Some(folder) = self.output_folder {
            let model = config.model().map_err(|e| self.failed(e))?.to_string();
            let write = |name, content| std::fs::write(folder.join(name), content);
            std::fs::create_dir_all(folder)
                .and_then(|()| write("model.yaml", model))
                .and_then(|()| write("prefix.yaml", config.prefix_yaml()))
                .map_err(|e| self.failed(format!("Cannot write in {}: {e}", folder.display())))?;
        } else {
            let documents = config.to_documents().map_err(|e| self.failed(e))?;
            write!(writer, "{documents}").map_err(|e| self.failed(e))?;
        }
        self.rudof.rdf_config = Some(config);
        Ok(())
    }

    fn shex(&self) -> Result<&ShExSchema> {
        Ok(self.rudof.shex_schema.as_ref().ok_or(ShExError::NoShExSchemaLoaded)?)
    }

    fn shacl(&self) -> Result<&IRSchema> {
        Ok(self
            .rudof
            .shacl_shapes
            .as_ref()
            .ok_or(ShaclError::NoShaclShapesLoaded)?)
    }

    fn write_loaded_shex<W: io::Write>(&self, writer: &mut W) -> Result<()> {
        let format = self.output_format.try_into()?;
        serialize_shex_schema(
            self.rudof,
            self.shape,
            None,
            None,
            None,
            self.show_time,
            None,
            Some(&format),
            None,
            writer,
        )
    }

    fn write_loaded_shacl<W: io::Write>(&self, writer: &mut W) -> Result<()> {
        serialize_shacl_schema(self.rudof, Some(&self.output_format.try_into()?), None, writer)
    }

    /// Writes the targets of the SHACL shapes that are loaded.
    fn write_shapemap<W: io::Write>(&mut self, writer: &mut W) -> Result<()> {
        let format = self.output_format.try_into()?;
        let shapemap = Targets2ShapeMap::new()
            .convert(self.shacl()?)
            .map_err(|e| self.failed(e))?;
        // A shape map does not declare its prefixes, so write complete IRIs
        let no_prefixes = PrefixMap::new();
        self.rudof.shapemap = Some(
            shapemap
                .with_nodes_prefixmap(&no_prefixes)
                .with_shapes_prefixmap(&no_prefixes),
        );
        serialize_shapemap(self.rudof, Some(&format), None, writer)
    }

    fn write_sparql<W: io::Write>(&self, coshamo: &CoShaMo, writer: &mut W) -> Result<()> {
        let shape = self.shape.map(ShapeMapParser::parse_iri_ref).transpose();
        let shape = shape.map_err(|e| self.failed(e))?;
        let shape = shape.map(|shape| coshamo.prefixmap().resolve_iriref(shape)).transpose();
        let shape = shape.map_err(|e| self.failed(e))?.map(ShapeLabel::Iri);
        // The model does not have the base IRI of the schema
        let base = match self.input_mode {
            ConversionMode::ShEx => self.shex()?.base(),
            _ => None,
        };
        let query = CoShaMo2Sparql::new(self.rudof.config.shex2sparql())
            .convert(coshamo, shape.as_ref())
            .map_err(|e| self.failed(e))?;
        write!(writer, "{}", query.with_base(base)).map_err(|e| self.failed(e))
    }

    fn write_uml<W: io::Write>(&self, coshamo: &CoShaMo, writer: &mut W) -> Result<()> {
        let config = self.rudof.config.shex2uml();
        let viz_config = self.rudof.config.viz();
        let mut uml = CoShaMo2Uml::new(config);
        uml.convert(coshamo).map_err(|e| self.failed(e))?;

        let scope = self.shape.map_or_else(DiagramScope::all, DiagramScope::neighs);
        let engine = self.viz_engine.unwrap_or_else(|| match self.output_format {
            ResultConversionFormat::Html => VizEngine::default_html(),
            _ => VizEngine::default(),
        });
        let result = match self.output_format {
            ResultConversionFormat::PlantUML | ResultConversionFormat::Default => {
                uml.as_plantuml(writer, &scope, viz_config)
            },
            ResultConversionFormat::Html => uml.as_html(writer, &scope, engine, viz_config),
            ResultConversionFormat::Svg | ResultConversionFormat::Png => {
                let format = match self.output_format {
                    ResultConversionFormat::Svg => ImageFormat::Svg,
                    _ => ImageFormat::Png,
                };
                uml.as_image(writer, format, &scope, engine, viz_config, config.plantuml_path())
            },
            _ => return Err(self.failed("Unsupported UML output format")),
        };
        result.map_err(|e| self.failed(e))
    }

    fn write_html(&self, coshamo: &CoShaMo) -> Result<()> {
        let folder = self
            .output_folder
            .ok_or_else(|| self.failed("Output folder must be specified for HTML conversion"))?;
        let config = self.rudof.config.shex2html().clone().with_target_folder(folder);
        let templates = match self.templates_folder {
            Some(templates) => templates.to_path_buf(),
            None => config.template_folder().map(PathBuf::from).ok_or_else(|| {
                self.failed("Templates folder must be specified for HTML conversion if not configured in RudofConfig")
            })?,
        };
        let mut html = CoShaMo2Html::new(config).with_viz_config(self.rudof.config.viz().clone());
        html.convert(coshamo).map_err(|e| self.failed(e))?;
        html.export_schema(templates).map_err(|e| self.failed(e))
    }

    fn unsupported(&self) -> RudofError {
        ConversionError::UnsupportedConversion {
            input_mode: self.input_mode.to_string(),
            output_mode: self.output_mode.to_string(),
        }
        .into()
    }

    fn failed(&self, error: impl Display) -> RudofError {
        ConversionError::FailedConversion {
            input_mode: self.input_mode.to_string(),
            output_mode: self.output_mode.to_string(),
            input_format: self.input_format.to_string(),
            output_format: self.output_format.to_string(),
            error: error.to_string(),
        }
        .into()
    }
}

#[cfg(feature = "rdf-config")]
fn read_sibling(url: &UrlSpec, name: &str) -> std::result::Result<String, InputSpecError> {
    let sibling = url.url().join(name).map_err(|e| InputSpecError::UrlDerefError {
        url: url.url().clone(),
        error: e.to_string(),
    })?;
    let mut text = String::new();
    InputSpec::Url(UrlSpec::parse(sibling.as_str())?)
        .open_read(None, name)?
        .read_to_string(&mut text)
        .map_err(|e| InputSpecError::UrlDerefError {
            url: sibling,
            error: e.to_string(),
        })?;
    Ok(text)
}

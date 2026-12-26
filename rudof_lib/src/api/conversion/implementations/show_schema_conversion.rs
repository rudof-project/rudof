use crate::{
    Result, Rudof,
    api::{
        shacl::implementations::{load_shacl_schema, serialize_shacl_schema},
        shex::implementations::{load_shex_schema, read_shapemap_compact, serialize_shapemap, serialize_shex_schema},
    },
    errors::ConversionError,
    formats::{
        ConversionFormat, ConversionMode, DataReaderMode, InputSpec, ResultConversionFormat, ResultConversionMode,
        ShExFormat,
    },
    utils::get_base_iri,
};
use prefixmap::PrefixMap;
use rudof_viz::{DiagramScope, ImageFormat, VizConfig, VizEngine};
use shapes_converter::{ShEx2Html, ShEx2Shacl, ShEx2Sparql, ShEx2Uml, Shacl2ShEx, ShapeMap2Targets, Targets2ShapeMap};
use shex_ast::ShapeMapParser;
use std::{
    io,
    path::{Path, PathBuf},
};
#[cfg(feature = "dctap")]
use {crate::api::dctap::implementations::load_dctap, shapes_converter::Tap2ShEx};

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
    let viz_engine = viz_engine.copied().unwrap_or_else(|| {
        if *output_format == ResultConversionFormat::Html {
            VizEngine::default_html()
        } else {
            VizEngine::default()
        }
    });
    match (input_mode, output_mode) {
        (ConversionMode::ShEx, ResultConversionMode::ShEx) => show_schema_conversion_shex_to_shex(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            shape,
            show_time,
            writer,
        ),
        (ConversionMode::ShEx, ResultConversionMode::Shacl) => show_schema_conversion_shex_to_shacl(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            shapemap,
            writer,
        ),
        (ConversionMode::ShEx, ResultConversionMode::Sparql) => show_schema_conversion_shex_to_sparql(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            shape,
            writer,
        ),
        (ConversionMode::ShEx, ResultConversionMode::Uml) => show_schema_conversion_shex_to_uml(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            shape,
            viz_engine,
            writer,
        ),
        (ConversionMode::ShEx, ResultConversionMode::Html) => match output_folder {
            Some(of) => show_schema_conversion_shex_to_html(
                rudof,
                schema,
                base,
                reader_mode,
                input_format,
                output_format,
                templates_folder,
                of,
            ),
            None => Err(ConversionError::FailedConversion {
                input_mode: "shex".to_owned(),
                output_mode: "html".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: "Output folder must be specified for HTML conversion".to_owned(),
            })?,
        },
        (ConversionMode::Shacl, ResultConversionMode::Shacl) => {
            show_schema_conversion_shacl_to_shacl(rudof, schema, base, reader_mode, input_format, output_format, writer)
        },
        (ConversionMode::Shacl, ResultConversionMode::ShEx) => show_schema_conversion_shacl_to_shex(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            shape,
            show_time,
            writer,
        ),
        (ConversionMode::Shacl, ResultConversionMode::ShapeMap) => show_schema_conversion_shacl_to_shapemap(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            writer,
        ),
        // DCTAP conversions need the `dctap` feature; without it they are unsupported.
        #[cfg(feature = "dctap")]
        (ConversionMode::Dctap, ResultConversionMode::ShEx) => show_schema_conversion_dctap_to_shex(
            rudof,
            schema,
            base,
            reader_mode,
            input_format,
            output_format,
            shape,
            show_time,
            writer,
        ),
        #[cfg(feature = "dctap")]
        (ConversionMode::Dctap, ResultConversionMode::Uml) => {
            show_schema_conversion_dctap_to_uml(rudof, schema, input_format, output_format, shape, viz_engine, writer)
        },
        #[cfg(feature = "dctap")]
        (ConversionMode::Dctap, ResultConversionMode::Html) => match output_folder {
            Some(of) => {
                show_schema_conversion_dctap_to_html(rudof, schema, input_format, output_format, templates_folder, of)
            },
            None => Err(ConversionError::FailedConversion {
                input_mode: "dctap".to_owned(),
                output_mode: "html".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: "Output folder must be specified for HTML conversion".to_owned(),
            })?,
        },
        _ => Err(ConversionError::UnsupportedConversion {
            input_mode: input_mode.to_string(),
            output_mode: output_mode.to_string(),
        })?,
    }
}

fn show_schema_conversion_shex_to_shex<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    show_time: Option<bool>,
    writer: &mut W,
) -> Result<()> {
    load_shex_schema(rudof, schema, Some(&(*input_format).try_into()?), base, reader_mode)?;

    serialize_shex_schema(
        rudof,
        shape,
        None,
        None,
        None,
        show_time,
        None,
        Some(&(*output_format).try_into()?),
        None,
        writer,
    )?;

    Ok(())
}

fn show_schema_conversion_shex_to_sparql<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    writer: &mut W,
) -> Result<()> {
    let shape = match &shape {
        None => None,
        Some(shape_str) => {
            let iri_shape =
                ShapeMapParser::parse_iri_ref(shape_str).map_err(|error| ConversionError::FailedConversion {
                    input_mode: "shex".to_owned(),
                    output_mode: "sparql".to_owned(),
                    input_format: input_format.to_string(),
                    output_format: output_format.to_string(),
                    error: error.to_string(),
                })?;
            Some(iri_shape)
        },
    };

    load_shex_schema(rudof, schema, Some(&(*input_format).try_into()?), base, reader_mode)?;

    let converter = ShEx2Sparql::new(rudof.config.shex2sparql());
    let sparql = converter
        .convert(rudof.shex_schema.as_ref().unwrap(), shape)
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "sparql".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    write!(writer, "{sparql}").map_err(|error| ConversionError::FailedConversion {
        input_mode: "shex".to_owned(),
        output_mode: "sparql".to_owned(),
        input_format: input_format.to_string(),
        output_format: output_format.to_string(),
        error: error.to_string(),
    })?;

    Ok(())
}

fn show_schema_conversion_shex_to_uml<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    viz_engine: VizEngine,
    writer: &mut W,
) -> Result<()> {
    load_shex_schema(rudof, schema, Some(&(*input_format).try_into()?), base, reader_mode)?;

    let mut converter = ShEx2Uml::new(rudof.config.shex2uml());
    converter
        .convert(rudof.shex_schema.as_ref().unwrap())
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "uml".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    generate_uml_output(
        converter,
        shape,
        writer,
        input_format,
        output_format,
        viz_engine,
        rudof.config.viz(),
        rudof.config.shex2uml().plantuml_path(),
    )
}

fn generate_uml_output<P: AsRef<Path>, W: io::Write>(
    uml_converter: ShEx2Uml,
    maybe_shape: Option<&str>,
    writer: &mut W,
    input_format: &ConversionFormat,
    result_format: &ResultConversionFormat,
    viz_engine: VizEngine,
    viz_config: &VizConfig,
    plantuml_path: P,
) -> Result<()> {
    let mode = if let Some(str) = maybe_shape {
        DiagramScope::neighs(str)
    } else {
        DiagramScope::all()
    };
    match result_format {
        ResultConversionFormat::PlantUML | ResultConversionFormat::Default => {
            uml_converter.as_plantuml(writer, &mode, viz_config).map_err(|error| {
                ConversionError::FailedConversion {
                    input_mode: "shex".to_owned(),
                    output_mode: "uml".to_owned(),
                    input_format: input_format.to_string(),
                    output_format: result_format.to_string(),
                    error: error.to_string(),
                }
            })?;
            Ok(())
        },
        ResultConversionFormat::Svg => {
            uml_converter
                .as_image(writer, ImageFormat::Svg, &mode, viz_engine, viz_config, plantuml_path)
                .map_err(|error| ConversionError::FailedConversion {
                    input_mode: "shex".to_owned(),
                    output_mode: "uml".to_owned(),
                    input_format: input_format.to_string(),
                    output_format: result_format.to_string(),
                    error: error.to_string(),
                })?;
            Ok(())
        },
        ResultConversionFormat::Html => {
            uml_converter
                .as_html(writer, &mode, viz_engine, viz_config)
                .map_err(|error| ConversionError::FailedConversion {
                    input_mode: "shex".to_owned(),
                    output_mode: "uml".to_owned(),
                    input_format: input_format.to_string(),
                    output_format: result_format.to_string(),
                    error: error.to_string(),
                })?;
            Ok(())
        },
        ResultConversionFormat::Png => {
            uml_converter
                .as_image(writer, ImageFormat::Png, &mode, viz_engine, viz_config, plantuml_path)
                .map_err(|error| ConversionError::FailedConversion {
                    input_mode: "shex".to_owned(),
                    output_mode: "uml".to_owned(),
                    input_format: input_format.to_string(),
                    output_format: result_format.to_string(),
                    error: error.to_string(),
                })?;
            Ok(())
        },
        _ => Err(ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "uml".to_owned(),
            input_format: input_format.to_string(),
            output_format: result_format.to_string(),
            error: "Unsupported UML output format".to_owned(),
        })?,
    }
}

fn show_schema_conversion_shex_to_html<P: AsRef<Path>>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    templates_folder: Option<&Path>,
    output_folder: P,
) -> Result<()> {
    load_shex_schema(rudof, schema, Some(&(*input_format).try_into()?), base, reader_mode)?;

    let shex2html_config = rudof.config.shex2html().clone().with_target_folder(output_folder);

    let mut converter = ShEx2Html::new(shex2html_config.clone()).with_viz_config(rudof.config.viz().clone());
    converter
        .convert(rudof.shex_schema.as_ref().unwrap())
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "html".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    let resolved_template = match templates_folder {
        Some(tf) => tf.to_path_buf(),
        None => shex2html_config
            .template_folder()
            .map(PathBuf::from)
            .ok_or(ConversionError::FailedConversion {
                input_mode: "shex".to_owned(),
                output_mode: "html".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: "Templates folder must be specified for HTML conversion if not configured in RudofConfig"
                    .to_owned(),
            })?,
    };
    converter
        .export_schema(resolved_template)
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "html".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    Ok(())
}

fn show_schema_conversion_shacl_to_shacl<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    writer: &mut W,
) -> Result<()> {
    load_shacl_schema(
        rudof,
        Some(schema),
        Some(&(*input_format).try_into()?),
        base,
        reader_mode,
    )?;

    serialize_shacl_schema(rudof, Some(&(*output_format).try_into()?), None, writer)?;

    Ok(())
}

fn show_schema_conversion_shex_to_shacl<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shapemap: Option<&InputSpec>,
    writer: &mut W,
) -> Result<()> {
    load_shex_schema(rudof, schema, Some(&(*input_format).try_into()?), base, reader_mode)?;

    let failed = |error: String| ConversionError::FailedConversion {
        input_mode: "shex".to_owned(),
        output_mode: "shacl".to_owned(),
        input_format: input_format.to_string(),
        output_format: output_format.to_string(),
        error,
    };
    let schema = rudof.shex_schema.as_ref().unwrap();
    let mut shapes = ShEx2Shacl::new().convert(schema).map_err(|e| failed(e.to_string()))?;
    if let Some(shapemap) = shapemap {
        let base = get_base_iri(rudof, base)?;
        let prefixmap = schema.prefixmap().unwrap_or_default();
        let shapemap = read_shapemap_compact(shapemap, prefixmap.clone(), prefixmap, base.clone(), base)?;
        ShapeMap2Targets::new()
            .add_targets(&mut shapes, &shapemap, schema)
            .map_err(|e| failed(e.to_string()))?;
    }
    rudof.shacl_shapes = Some(shapes);

    serialize_shacl_schema(rudof, Some(&(*output_format).try_into()?), None, writer)
}

fn show_schema_conversion_shacl_to_shapemap<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    writer: &mut W,
) -> Result<()> {
    let shapemap_format = (*output_format).try_into()?;
    load_shacl_schema(
        rudof,
        Some(schema),
        Some(&(*input_format).try_into()?),
        base,
        reader_mode,
    )?;

    let shapemap = Targets2ShapeMap::new()
        .convert(rudof.shacl_shapes.as_ref().unwrap())
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shacl".to_owned(),
            output_mode: "shapemap".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;
    // A shape map does not declare its prefixes, so write complete IRIs
    let no_prefixes = PrefixMap::new();
    rudof.shapemap = Some(
        shapemap
            .with_nodes_prefixmap(&no_prefixes)
            .with_shapes_prefixmap(&no_prefixes),
    );

    serialize_shapemap(rudof, Some(&shapemap_format), None, writer)
}

fn show_schema_conversion_shacl_to_shex<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    show_time: Option<bool>,
    writer: &mut W,
) -> Result<()> {
    load_shacl_schema(
        rudof,
        Some(schema),
        Some(&(*input_format).try_into()?),
        base,
        reader_mode,
    )?;

    let mut converter = Shacl2ShEx::new(rudof.config.shacl2shex());
    converter
        .convert(rudof.shacl_shapes.as_ref().unwrap())
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shacl".to_owned(),
            output_mode: "shex".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    let shex_schema = InputSpec::Str(converter.current_shex().to_string());
    load_shex_schema(rudof, &shex_schema, Some(&ShExFormat::ShExJ), base, reader_mode)?;

    serialize_shex_schema(
        rudof,
        shape,
        None,
        None,
        None,
        show_time,
        None,
        Some(&(*output_format).try_into()?),
        None,
        writer,
    )?;

    Ok(())
}

#[cfg(feature = "dctap")]
fn show_schema_conversion_dctap_to_shex<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    base: Option<&str>,
    reader_mode: Option<&DataReaderMode>,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    show_time: Option<bool>,
    writer: &mut W,
) -> Result<()> {
    load_dctap(rudof, schema, Some(&(*input_format).try_into()?))?;

    let converter = Tap2ShEx::new(rudof.config.tap2shex());
    let shex_schema =
        converter
            .convert(rudof.dctap.as_ref().unwrap())
            .map_err(|error| ConversionError::FailedConversion {
                input_mode: "dctap".to_owned(),
                output_mode: "shex".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: error.to_string(),
            })?;

    let shex_schema = InputSpec::Str(shex_schema.to_string());
    load_shex_schema(rudof, &shex_schema, Some(&ShExFormat::ShExJ), base, reader_mode)?;

    serialize_shex_schema(
        rudof,
        shape,
        None,
        None,
        None,
        show_time,
        Some(false),
        Some(&(*output_format).try_into()?),
        None,
        writer,
    )?;

    Ok(())
}

#[cfg(feature = "dctap")]
fn show_schema_conversion_dctap_to_uml<W: io::Write>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    shape: Option<&str>,
    viz_engine: VizEngine,
    writer: &mut W,
) -> Result<()> {
    load_dctap(rudof, schema, Some(&(*input_format).try_into()?))?;

    let converter = Tap2ShEx::new(rudof.config.tap2shex());
    let shex_schema =
        converter
            .convert(rudof.dctap.as_ref().unwrap())
            .map_err(|error| ConversionError::FailedConversion {
                input_mode: "dctap".to_owned(),
                output_mode: "shex".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: error.to_string(),
            })?;

    let mut converter = ShEx2Uml::new(rudof.config.shex2uml());
    converter
        .convert(&shex_schema)
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "dctap".to_owned(),
            output_mode: "uml".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    generate_uml_output(
        converter,
        shape,
        writer,
        input_format,
        output_format,
        viz_engine,
        rudof.config.viz(),
        rudof.config.shex2uml().plantuml_path(),
    )
}

#[cfg(feature = "dctap")]
fn show_schema_conversion_dctap_to_html<P: AsRef<Path>>(
    rudof: &mut Rudof,
    schema: &InputSpec,
    input_format: &ConversionFormat,
    output_format: &ResultConversionFormat,
    templates_folder: Option<&Path>,
    output_folder: P,
) -> Result<()> {
    load_dctap(rudof, schema, Some(&(*input_format).try_into()?))?;

    let converter = Tap2ShEx::new(rudof.config.tap2shex());
    let shex_schema =
        converter
            .convert(rudof.dctap.as_ref().unwrap())
            .map_err(|error| ConversionError::FailedConversion {
                input_mode: "dctap".to_owned(),
                output_mode: "shex".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: error.to_string(),
            })?;

    let shex2html_config = rudof.config.shex2html().clone().with_target_folder(output_folder);

    let mut converter = ShEx2Html::new(shex2html_config.clone()).with_viz_config(rudof.config.viz().clone());
    converter
        .convert(&shex_schema)
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "html".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    let resolved_template = match templates_folder {
        Some(tf) => tf.to_path_buf(),
        None => shex2html_config
            .template_folder()
            .map(PathBuf::from)
            .ok_or(ConversionError::FailedConversion {
                input_mode: "shex".to_owned(),
                output_mode: "html".to_owned(),
                input_format: input_format.to_string(),
                output_format: output_format.to_string(),
                error: "Templates folder must be specified for HTML conversion if not configured in RudofConfig"
                    .to_owned(),
            })?,
    };
    converter
        .export_schema(resolved_template)
        .map_err(|error| ConversionError::FailedConversion {
            input_mode: "shex".to_owned(),
            output_mode: "html".to_owned(),
            input_format: input_format.to_string(),
            output_format: output_format.to_string(),
            error: error.to_string(),
        })?;

    Ok(())
}

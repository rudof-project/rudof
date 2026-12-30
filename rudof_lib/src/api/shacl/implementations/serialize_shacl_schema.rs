use shacl::rdf::ShaclWriter;
use shacl::visualizer::VisualShaclSchema;

use crate::{
    Result, Rudof,
    api::data::{implementations::plantuml_path, write_pretty_json},
    errors::ShaclError,
    formats::ShaclFormat,
};
use rudof_rdf::{rdf_core::RDFFormat, rdf_impl::OxigraphInMemory};
use rudof_viz::{DiagramScope, ImageFormat, VizEngine};
use std::io;

pub fn serialize_shacl_schema<W: io::Write>(
    rudof: &Rudof,
    shacl_format: Option<&ShaclFormat>,
    viz_engine: Option<&VizEngine>,
    writer: &mut W,
) -> Result<()> {
    let shacl_format = shacl_format.copied().unwrap_or_default();

    let shacl_shapes = rudof.shacl_shapes.as_deref().ok_or(ShaclError::NoShaclShapesLoaded)?;

    if shacl_format.is_visualization_format() {
        return draw_shacl_schema(rudof, shacl_shapes, shacl_format, viz_engine, writer);
    }

    if shacl_format == ShaclFormat::Internal {
        write!(writer, "{shacl_shapes}").map_err(|e| ShaclError::FailedIoOperation { error: e.to_string() })?;
    } else {
        let rdf_format: RDFFormat = shacl_format.try_into()?;
        let mut shacl_writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();

        shacl_writer
            .register(shacl_shapes)
            .map_err(|e| ShaclError::FailedIoOperation { error: e.to_string() })?;

        if rdf_format == RDFFormat::JsonLd && rudof.config.rdf_data().pretty_json() {
            let mut buf = Vec::new();
            shacl_writer
                .serialize(&rdf_format, &mut buf)
                .map_err(|e| ShaclError::FailedIoOperation { error: e.to_string() })?;
            write_pretty_json(writer, &buf, rudof.config.rdf_data().colorize_json())
                .map_err(|e| ShaclError::FailedIoOperation { error: e.to_string() })?;
        } else {
            shacl_writer
                .serialize(&rdf_format, writer)
                .map_err(|e| ShaclError::FailedIoOperation { error: e.to_string() })?;
        }
    }

    Ok(())
}

/// Draws the shapes as a class diagram, with the `[shacl.visualization]` configuration.
fn draw_shacl_schema<W: io::Write>(
    rudof: &Rudof,
    shacl_shapes: &shacl::ir::IRSchema,
    format: ShaclFormat,
    viz_engine: Option<&VizEngine>,
    writer: &mut W,
) -> Result<()> {
    let viz_engine = viz_engine.copied().unwrap_or_else(|| {
        if format == ShaclFormat::Html {
            VizEngine::default_html()
        } else {
            VizEngine::default()
        }
    });
    let failed = |error: String| ShaclError::FailedDrawingShaclSchema {
        format: format.to_string(),
        error,
    };
    let visual = VisualShaclSchema::from_schema(shacl_shapes, rudof.config.shacl().visualization().clone());
    let viz_config = rudof.config.viz();
    match format {
        ShaclFormat::PlantUML => visual
            .as_plantuml(writer, &DiagramScope::all(), viz_config)
            .map_err(|e| failed(e.to_string()))?,
        ShaclFormat::Html => visual
            .as_html(writer, &DiagramScope::all(), viz_engine, viz_config)
            .map_err(|e| failed(e.to_string()))?,
        _ => {
            let image_format = if format == ShaclFormat::Png {
                ImageFormat::Png
            } else {
                ImageFormat::Svg
            };
            visual
                .as_image(
                    writer,
                    image_format,
                    &DiagramScope::all(),
                    viz_engine,
                    viz_config,
                    plantuml_path(rudof),
                )
                .map_err(|e| failed(e.to_string()))?
        },
    }
    Ok(())
}

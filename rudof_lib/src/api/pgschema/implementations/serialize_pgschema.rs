use crate::{Result, Rudof, api::data::implementations::plantuml_path, errors::PgSchemaError, formats::PgSchemaFormat};
use pgschema::visualizer::VisualPGSchema;
use rudof_viz::{DiagramScope, ImageFormat, VizEngine};
use std::io;

pub fn serialize_pgschema<W: io::Write>(
    rudof: &Rudof,
    result_pg_schema_format: Option<&PgSchemaFormat>,
    viz_engine: Option<&VizEngine>,
    writer: &mut W,
) -> Result<()> {
    let pg_schema = rudof.pg_schema.as_ref().ok_or(PgSchemaError::NoPgschemaLoaded)?;
    let format = result_pg_schema_format.copied().unwrap_or_default();
    let viz_engine = viz_engine.copied().unwrap_or_else(|| {
        if format == PgSchemaFormat::Html {
            VizEngine::default_html()
        } else {
            VizEngine::default()
        }
    });
    let failed = |error: String| PgSchemaError::FailedDrawingPgSchema {
        format: format.to_string(),
        error,
    };

    let visual = VisualPGSchema::from_schema(pg_schema, rudof.config.pg().visualization().clone());
    let viz_config = rudof.config.viz();
    match format {
        PgSchemaFormat::PgSchemaC => {
            write!(writer, "{pg_schema}").map_err(|e| PgSchemaError::FailedIoOperation { error: e.to_string() })?
        },
        PgSchemaFormat::PlantUML => visual
            .as_plantuml(writer, &DiagramScope::all(), viz_config)
            .map_err(|e| failed(e.to_string()))?,
        PgSchemaFormat::Html => visual
            .as_html(writer, &DiagramScope::all(), viz_engine, viz_config)
            .map_err(|e| failed(e.to_string()))?,
        PgSchemaFormat::Svg | PgSchemaFormat::Png => {
            let image_format = if format == PgSchemaFormat::Svg {
                ImageFormat::Svg
            } else {
                ImageFormat::Png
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

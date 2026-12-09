//! Interactive diagrams: rudof writes RDF data, ShEx schemas and UML conversions as HTML pages
//! drawn with D3, Cytoscape.js or JointJS.

#[cfg(target_family = "wasm")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use rudof_lib::{
    Rudof, RudofConfig,
    formats::{DataFormat, InputSpec, ResultDataFormat, VizEngine},
};
use std::str::FromStr;
use rudof_lib::errors::RudofError;

const DATA: &str = r#"
prefix : <http://example.org/>
:alice :knows :bob ; :name "Alice" .
"#;

const SHEX: &str = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :worksFor @:Company * }
:Company { :name xsd:string }
"#;

/// The engines, with a piece of the URL of the library their pages load.
const ENGINES: [(VizEngine, &str); 3] = [
    (VizEngine::D3, "/d3@"),
    (VizEngine::Cytoscape, "/cytoscape@"),
    (VizEngine::JointJs, "/@joint/core@"),
];

/// A `Rudof` with a base IRI, which `wasm` needs, because it has no current directory.
fn new_rudof() -> Rudof {
    Rudof::new(RudofConfig::from_str("base_iri = \"http://example.org/\"").unwrap())
}

fn rudof_with_data() -> Rudof {
    let mut rudof = new_rudof();
    rudof
        .load_data()
        .with_data(&[InputSpec::str(DATA)])
        .with_data_format(&DataFormat::Turtle)
        .execute()
        .unwrap();
    rudof
}

fn data_as(rudof: &mut Rudof, format: ResultDataFormat, engine: Option<VizEngine>) -> rudof_lib::Result<String> {
    let mut output = Vec::new();
    let builder = rudof.serialize_data(&mut output).with_result_data_format(&format);
    match engine.as_ref() {
        Some(engine) => builder.with_viz_engine(engine).execute()?,
        None => builder.execute()?,
    }
    String::from_utf8(output).map_err(|e| RudofError::Generic { error: e.to_string() })
}

fn assert_page(html: &str, library: &str) {
    assert!(html.starts_with("<!DOCTYPE html>"), "not an HTML page: {html}");
    assert!(html.contains(library), "the page doesn't load {library}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_is_a_result_data_format() {
        assert_eq!(ResultDataFormat::from_str("html").unwrap(), ResultDataFormat::Html);
        assert_eq!(ResultDataFormat::Html.to_string(), "html");
    }

    #[test]
    fn data_as_an_interactive_page_with_each_engine() {
        let mut rudof = rudof_with_data();
        for (engine, library) in ENGINES {
            let html = data_as(&mut rudof, ResultDataFormat::Html, Some(engine)).unwrap();
            assert_page(&html, library);
            assert!(html.contains(r#""label":"\"Alice\"""#), "{engine}: {html}");
        }
    }

    #[test]
    fn data_as_an_interactive_page_uses_d3_by_default() {
        let mut rudof = rudof_with_data();
        let html = data_as(&mut rudof, ResultDataFormat::Html, None).unwrap();
        assert_page(&html, "/d3@");
    }

    #[test]
    fn data_as_an_interactive_page_rejects_an_image_engine() {
        let mut rudof = rudof_with_data();
        let err = data_as(&mut rudof, ResultDataFormat::Html, Some(VizEngine::PlantUml)).unwrap_err();
        assert!(err.to_string().contains("plantuml"), "{err}");
    }

    #[test]
    fn data_as_an_image_rejects_an_interactive_engine() {
        let mut rudof = rudof_with_data();
        let err = data_as(&mut rudof, ResultDataFormat::Svg, Some(VizEngine::D3)).unwrap_err();
        assert!(err.to_string().contains("html"), "{err}");
    }
}

#[cfg(feature = "conversion")]
#[cfg(test)]
mod shex {
    use super::*;
    use rudof_lib::formats::{
        ConversionFormat, ConversionMode, ResultConversionFormat, ResultConversionMode, ShExFormat,
    };
    // An explicit import, because the glob import of `test` clashes with the prelude's.
    #[cfg(target_family = "wasm")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn shex_as(format: ShExFormat, engine: Option<VizEngine>, shape: Option<&str>) -> rudof_lib::Result<String> {
        let mut rudof = new_rudof();
        rudof.load_shex_schema(&InputSpec::str(SHEX)).execute()?;
        let mut output = Vec::new();
        let mut builder = rudof
            .serialize_shex_schema(&mut output)
            .with_result_shex_format(&format);
        if let Some(shape) = shape {
            builder = builder.with_shape(shape);
        }
        match engine.as_ref() {
            Some(engine) => builder.with_viz_engine(engine).execute()?,
            None => builder.execute()?,
        }
        String::from_utf8(output).map_err(|e| RudofError::Generic { error: e.to_string() })
    }

    fn convert_as(format: ResultConversionFormat, engine: Option<VizEngine>) -> rudof_lib::Result<String> {
        let mut rudof = new_rudof();
        let schema = InputSpec::str(SHEX);
        let mut output = Vec::new();
        let builder = rudof.show_schema_conversion(
            &schema,
            &ConversionMode::ShEx,
            &ResultConversionMode::Uml,
            &ConversionFormat::ShExC,
            &format,
            &mut output,
        );
        match engine.as_ref() {
            Some(engine) => builder.with_viz_engine(engine).execute()?,
            None => builder.execute()?,
        }
        String::from_utf8(output).map_err(|e| RudofError::Generic { error: e.to_string() })
    }

    #[test]
    fn html_is_a_shex_format() {
        assert_eq!(ShExFormat::from_str("html").unwrap(), ShExFormat::Html);
        assert_eq!(ShExFormat::Html.to_string(), "html");
    }

    #[test]
    fn shex_schema_as_an_interactive_page_with_each_engine() {
        for (engine, library) in ENGINES {
            let html = shex_as(ShExFormat::Html, Some(engine), None).unwrap();
            assert_page(&html, library);
            assert!(html.contains(r#""label":":Person""#), "{engine}");
            assert!(html.contains(r#""label":":Company""#), "{engine}");
        }
    }

    #[test]
    fn shex_schema_as_an_interactive_page_uses_d3_by_default() {
        let html = shex_as(ShExFormat::Html, None, None).unwrap();
        assert_page(&html, "/d3@");
    }

    #[test]
    fn shex_schema_as_an_interactive_page_of_one_shape() {
        let html = shex_as(ShExFormat::Html, Some(VizEngine::Cytoscape), Some(":Company")).unwrap();
        assert!(html.contains(r#""label":":Company""#));
    }

    #[test]
    fn shex_schema_as_an_interactive_page_rejects_an_image_engine() {
        let err = shex_as(ShExFormat::Html, Some(VizEngine::GraphViz), None).unwrap_err();
        assert!(err.to_string().contains("graphviz"), "{err}");
    }

    #[test]
    fn uml_conversion_as_an_interactive_page_with_each_engine() {
        for (engine, library) in ENGINES {
            let html = convert_as(ResultConversionFormat::Html, Some(engine)).unwrap();
            assert_page(&html, library);
            assert!(html.contains(r#""label":":worksFor""#), "{engine}");
        }
    }

    #[test]
    fn uml_conversion_as_an_interactive_page_uses_d3_by_default() {
        let html = convert_as(ResultConversionFormat::Html, None).unwrap();
        assert_page(&html, "/d3@");
    }
}

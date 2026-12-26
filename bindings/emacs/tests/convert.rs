//! Tests of `convert_schema`, which the shexTest suite does not use.

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use emacs_rudof::validate::{convert_schema, read_data, validate_shex_quadruples};
    use rudof_lib::{Rudof, RudofConfig};

    const SCHEMA: &str = "PREFIX : <http://example.org/>\n:Person { :name . }";

    fn convert(rudof: &mut Rudof, input: &str, modes: (&str, &str), shapemap: Option<&str>) -> emacs::Result<String> {
        let (input_format, output_format) = match modes {
            ("shex", _) => (None, Some("turtle")),
            (_, "shex") => (Some("turtle"), Some("shexc")),
            _ => (Some("turtle"), None),
        };
        convert_schema(
            rudof,
            input.to_owned(),
            modes.0.to_owned(),
            modes.1.to_owned(),
            input_format.map(str::to_owned),
            output_format.map(str::to_owned),
            None,
            shapemap.map(str::to_owned),
        )
    }

    #[test]
    fn a_shapemap_becomes_targets_and_back() {
        let mut rudof = Rudof::new(RudofConfig::default());
        let shapes = convert(
            &mut rudof,
            SCHEMA,
            ("shex", "shacl"),
            Some(":alice@:Person, :bob@:Person"),
        )
        .unwrap();
        assert!(shapes.contains("sh:targetNode"), "{shapes}");

        let mut rudof = Rudof::new(RudofConfig::default());
        convert(&mut rudof, &shapes, ("shacl", "shex"), None).unwrap();
        let shapemap = convert(&mut rudof, &shapes, ("shacl", "shapemap"), None).unwrap();
        assert!(
            shapemap.contains("<http://example.org/alice>@<http://example.org/Person>"),
            "{shapemap}"
        );

        // The converted schema and its ShapeMap are ready for the validation
        let data = "<http://example.org/alice> <http://example.org/name> \"Alice\" .";
        read_data(&mut rudof, data.to_owned(), None, None).unwrap();
        let mut rows: Vec<(String, String)> = validate_shex_quadruples(&mut rudof)
            .unwrap()
            .into_iter()
            .map(|(node, _, status, _)| (node, status))
            .collect();
        rows.sort();
        assert_eq!(
            rows[0],
            ("http://example.org/alice".to_owned(), "conformant".to_owned())
        );
        assert_eq!(
            rows[1],
            ("http://example.org/bob".to_owned(), "nonconformant".to_owned())
        );
    }

    #[test]
    fn wrong_modes_and_shapemaps_are_errors() {
        let mut rudof = Rudof::new(RudofConfig::default());
        assert!(convert(&mut rudof, SCHEMA, ("shex", "bogus"), None).is_err());
        assert!(convert(&mut rudof, SCHEMA, ("shex", "shacl"), Some("_:b@:Person")).is_err());
    }

    #[test]
    fn a_coshamo_model_converts_to_the_other_languages_and_back() {
        let yaml = "shapes: { <http://example.org/S>: { properties: { <http://example.org/p>: {} } } }";
        let convert = |input: &str, from: &str, to: &str, format: &str| {
            convert_schema(
                &mut Rudof::new(RudofConfig::default()),
                input.to_owned(),
                from.to_owned(),
                to.to_owned(),
                None,
                Some(format.to_owned()),
                None,
                None,
            )
            .unwrap()
        };
        for (mode, format) in [("shex", "shexc"), ("shacl", "turtle"), ("dctap", "csv")] {
            let result = convert(yaml, "coshamo", mode, format);
            let model = convert(&result, mode, "coshamo", "yaml");
            let names = ["<http://example.org/p>", "\":p\""];
            assert!(names.iter().any(|name| model.contains(name)), "{mode}: {model}");
        }
    }
}

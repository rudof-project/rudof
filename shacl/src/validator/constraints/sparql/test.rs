//! The rules of `sh:sparql` that the test suite of the W3C does not cover.

#[cfg(all(feature = "sparql", not(target_family = "wasm")))]
#[cfg(test)]
mod tests {
    use crate::ir::IRSchema;
    use crate::rdf::{ShaclParser, ShaclWriter};
    use crate::validator::processor::{DataValidation, ShaclProcessor};
    use crate::validator::{ShaclConfig, ShaclValidationMode};
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
    use sparql_service::RdfData;

    const DATA: &str = "PREFIX ex: <http://example.org/> ex:a ex:p ex:bad . ex:b ex:p ex:good .";

    fn read(text: &str) -> RdfData {
        RdfData::from_str(text, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
    }

    fn compile(shapes: &str) -> IRSchema {
        let shapes = format!(
            "PREFIX ex: <http://example.org/>
PREFIX owl: <http://www.w3.org/2002/07/owl#>
PREFIX sh: <http://www.w3.org/ns/shacl#>
{shapes}"
        );
        ShaclParser::new(read(&shapes)).parse().unwrap().try_into().unwrap()
    }

    /// `schema` after it is written and read again.
    fn round_trip(schema: &IRSchema) -> IRSchema {
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(schema).unwrap();
        let mut text = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut text).unwrap();
        let text = String::from_utf8(text).unwrap();
        ShaclParser::new(read(&text)).parse().unwrap().try_into().unwrap()
    }

    /// Each result as its focus node and severity. The two engines give the same results, also
    /// after the shapes are written and read again.
    fn results(shapes: &str) -> Result<Vec<String>, String> {
        let schema = compile(shapes);
        let results = validate(&schema, &ShaclValidationMode::Native);
        assert_eq!(results, validate(&schema, &ShaclValidationMode::Sparql));
        assert_eq!(results, validate(&round_trip(&schema), &ShaclValidationMode::Native));
        results
    }

    fn validate(schema: &IRSchema, mode: &ShaclValidationMode) -> Result<Vec<String>, String> {
        let mut validator: DataValidation = read(DATA).into();
        let report = validator
            .validate(schema, mode, &ShaclConfig::default())
            .map_err(|e| e.to_string())?;
        let results = report.results().iter();
        let mut results: Vec<_> = results
            .map(|r| {
                let focus = r.focus_node().to_string().replace("http://example.org/", "");
                format!("{focus} {}", r.severity())
            })
            .collect();
        results.sort();
        Ok(results)
    }

    #[test]
    fn the_severity_of_the_constraint_has_priority() {
        let shape = |severity: &str| {
            let query = "SELECT $this { $this <http://example.org/p> <http://example.org/bad> }";
            format!("ex:S sh:targetNode ex:a ; sh:severity sh:Info ; sh:sparql [ sh:select '{query}' {severity} ] .")
        };
        assert_eq!(results(&shape("")).unwrap(), ["a Info"]);
        assert_eq!(results(&shape("; sh:severity sh:Warning")).unwrap(), ["a Warning"]);
        let own = results(&shape("; sh:severity ex:Mine")).unwrap();
        assert!(own[0].contains("Mine"), "{own:?}");
    }
}

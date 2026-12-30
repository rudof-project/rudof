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

    const QUERY: &str = "SELECT $this { $this ex:p ex:bad }";
    const DECLARE: &str = "sh:declare [ sh:prefix 'ex' ; sh:namespace 'http://example.org/' ]";

    /// The shape finds `ex:a` if its query, without `sh:prefixes`, knows the prefix `ex`.
    fn finds_a(constraint: &str, declarations: &str) -> bool {
        match results(&format!(
            "ex:S sh:targetNode ex:a , ex:b ; {constraint} . {declarations}"
        )) {
            Ok(results) => results == ["a Violation"],
            Err(e) => {
                assert!(e.contains("Prefix not found"), "{e}");
                false
            },
        }
    }

    #[test]
    fn a_query_without_prefixes_uses_the_ones_of_the_graph() {
        let constraint = format!("sh:sparql [ sh:select '{QUERY}' ]");
        for class in ["owl:Ontology", "sh:ShapesGraph", "sh:RulesGraph", "sh:DataGraph"] {
            assert!(
                finds_a(&constraint, &format!("ex:G a {class} ; {DECLARE} .")),
                "{class}"
            );
        }
        // Only the graphs that are an instance of these classes
        assert!(!finds_a(&constraint, &format!("ex:G {DECLARE} .")));
        // sh:prefixes replaces the declarations of the graph
        let empty = format!("sh:sparql [ sh:prefixes ex:Empty ; sh:select '{QUERY}' ]");
        assert!(!finds_a(&empty, &format!("ex:G a owl:Ontology ; {DECLARE} .")));
    }

    #[test]
    fn the_prefixes_of_the_graph_are_for_all_the_queries() {
        let graph = format!("ex:G a owl:Ontology ; {DECLARE} .");
        let component = format!(
            "{graph} ex:C a sh:ConstraintComponent ; sh:parameter [ sh:path ex:not ] ;
             sh:validator [ sh:ask 'ASK {{ FILTER NOT EXISTS {{ $value ex:p $not }} }}' ] ."
        );
        assert!(finds_a("ex:not ex:bad", &component));
        assert!(finds_a(
            "sh:expression [ sh:sparqlExpr 'NOT EXISTS { $this ex:p ex:bad }' ]",
            &graph
        ));
        let select = "sh:expression [ sh:select 'SELECT ?ok { BIND (NOT EXISTS { $this ex:p ex:bad } AS ?ok) }' ]";
        assert!(finds_a(select, &graph));
    }

    #[test]
    fn the_prefixes_follow_the_version_of_a_graph() {
        let graphs = format!(
            "ex:G owl:versionIRI ex:G1 ; owl:imports ex:H1 . ex:H owl:versionIRI ex:H1 ; owl:imports ex:G1 ; {DECLARE} ."
        );
        for source in ["ex:G", "ex:G1", "ex:H", "ex:H1", "ex:Empty , ex:G1"] {
            let constraint = format!("sh:sparql [ sh:prefixes {source} ; sh:select '{QUERY}' ]");
            assert!(finds_a(&constraint, &graphs), "{source}");
            let expression = "NOT EXISTS { $this ex:p ex:bad }";
            let constraint = format!("sh:expression [ sh:prefixes {source} ; sh:sparqlExpr '{expression}' ]");
            assert!(finds_a(&constraint, &graphs), "{source}");
        }
    }
}

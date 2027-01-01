//! Tests of the rest of the API mirrored from the Python bindings: node
//! inspection, materialization, ShEx checks and resolvers, schema conversion
//! and comparison, DCTAP, rdf-config, service descriptions and property graph
//! schemas. They run natively and on `wasm`.

#[cfg(test)]
mod tests {
    use rudof_wasm::Session;
    #[cfg(target_family = "wasm")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const DATA: &str = r#"
prefix : <http://example.org/>
:alice :name "Alice" ; :age 23 ; :knows :bob .
:bob   :name "Bob"   ; :age "unknown" .
"#;

    const SHEX_SCHEMA: &str = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :age xsd:integer ; :knows @:Person * }
"#;

    fn session_with_data() -> Session {
        let mut rudof = Session::new(None);
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof
    }

    // Graph comparison

    #[test]
    fn compare_data_relations() {
        let rudof = Session::new(None);
        let small = "prefix : <http://example.org/> :alice :knows [ :name \"Bob\" ] .";
        let renamed =
            "<http://example.org/alice> <http://example.org/knows> _:x .\n_:x <http://example.org/name> \"Bob\" .\n";
        let big = "prefix : <http://example.org/> :alice :knows [ :name \"Bob\" ] ; :name \"Alice\" .";
        let compare =
            |a: &str, b: &str, f2: Option<&str>| rudof.compare_data(a, b, None, f2, None, None, None, None).unwrap();
        assert_eq!(compare(small, renamed, Some("ntriples")), "isomorphic");
        assert_eq!(compare(small, big, None), "subgraph");
        assert_eq!(compare(big, small, None), "supergraph");
        assert_eq!(compare(small, DATA, None), "different");
    }

    #[test]
    fn compare_data_rdf12_and_errors() {
        let rudof = Session::new(None);
        let annotated = "prefix : <http://example.org/> :s :p :o {| :source :w |} .";
        let reified = "prefix : <http://example.org/> prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> \
                       :s :p :o . _:r rdf:reifies <<( :s :p :o )>> ; :source :w .";
        let relation = rudof
            .compare_data(annotated, reified, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(relation, "isomorphic");
        assert!(
            rudof
                .compare_data(annotated, reified, Some("nope"), None, None, None, None, None)
                .is_err()
        );
    }

    #[test]
    fn compare_data_modes() {
        let rudof = Session::new(None);
        let general = "prefix : <http://example.org/> :alice :knows [] .";
        let specific = "prefix : <http://example.org/> :alice :knows :bob .";
        let compare = |mode: Option<&str>| {
            rudof
                .compare_data(general, specific, None, None, None, None, None, mode)
                .unwrap()
        };
        assert_eq!(compare(None), "different");
        assert_eq!(compare(Some("homomorphic")), "different");
        assert_eq!(compare(Some("entailment")), "subgraph");
        let redundant = "prefix : <http://example.org/> :alice :knows [], [] .";
        let relation = rudof
            .compare_data(general, redundant, None, None, None, None, None, Some("homomorphic"))
            .unwrap();
        assert_eq!(relation, "equivalent");
        assert!(
            rudof
                .compare_data(general, specific, None, None, None, None, None, Some("subset"))
                .is_err()
        );
    }

    #[test]
    fn compare_loaded_data_with_other() {
        let rudof = session_with_data();
        let bigger = format!("{DATA}\n:carol :name \"Carol\" .");
        assert_eq!(
            rudof.compare_loaded_data(&bigger, None, None, None, None).unwrap(),
            "subgraph"
        );
        assert_eq!(
            rudof.compare_loaded_data(DATA, None, None, None, None).unwrap(),
            "isomorphic"
        );
        assert!(
            Session::new(None)
                .compare_loaded_data(DATA, None, None, None, None)
                .is_err()
        );
    }

    // Node inspection

    #[test]
    fn node_info() {
        let mut rudof = session_with_data();
        let info = rudof.node_info(":alice", None, None, Some(false), None).unwrap();
        assert!(info.contains("Alice"), "{info}");
        let info = rudof
            .node_info(":bob", None, Some("incoming"), Some(false), None)
            .unwrap();
        assert!(info.contains("alice"), "{info}");
    }

    #[test]
    fn triples() {
        let mut rudof = session_with_data();

        // No pattern walks the whole graph; each position narrows it.
        let all = rudof.triples(None, None, None, None, None).unwrap();
        assert_eq!(all.triples.len(), 5, "{all:?}");
        assert!(!all.truncated);
        let alices = rudof.triples(Some(":alice"), None, None, None, None).unwrap();
        assert_eq!(alices.triples.len(), 3, "{alices:?}");
        let names = rudof.triples(None, Some(":name"), None, None, None).unwrap();
        assert_eq!(names.triples.len(), 2, "{names:?}");
        let alice_name = rudof.triples(Some(":alice"), Some(":name"), None, None, None).unwrap();
        assert_eq!(alice_name.triples.len(), 1, "{alice_name:?}");
        assert_eq!(alice_name.triples[0].subject, "<http://example.org/alice>");
        assert_eq!(alice_name.triples[0].predicate, "<http://example.org/name>");
        assert_eq!(alice_name.triples[0].object, "\"Alice\"");

        // A pattern nothing matches is empty, not an error.
        let none = rudof.triples(Some(":carol"), None, None, None, None).unwrap();
        assert!(none.triples.is_empty());

        let limited = rudof.triples(None, None, None, None, Some(2)).unwrap();
        assert_eq!(limited.triples.len(), 2);
        assert!(limited.truncated);

        // The graph can be changed in place, and the change is visible at once.
        rudof.add_triple(":carol", ":name", "\"Carol\"", None).unwrap();
        assert_eq!(
            rudof
                .triples(Some(":carol"), None, None, None, None)
                .unwrap()
                .triples
                .len(),
            1
        );
        rudof.remove_triple(":carol", ":name", "\"Carol\"", None).unwrap();
        assert!(
            rudof
                .triples(Some(":carol"), None, None, None, None)
                .unwrap()
                .triples
                .is_empty()
        );

        // A literal cannot be the subject of a triple.
        let err = rudof.add_triple("\"Carol\"", ":name", ":carol", None).unwrap_err();
        assert!(err.to_string().contains("cannot be the subject"), "{err}");
    }

    #[test]
    fn triples_of_rdf_12_terms() {
        let mut rudof = session_with_data();

        // The RDF 1.2 terms are written as text like any other: a triple term, and a string
        // with a base direction, which is a different term from the same string without one.
        let triple_term = "<<( :alice :name \"Alice\" )>>";
        rudof.add_triple(":bob", ":believes", triple_term, None).unwrap();
        rudof
            .add_triple(":alice", ":greeting", "\"Shalom\"@he--rtl", None)
            .unwrap();
        rudof.add_triple(":alice", ":greeting", "\"Shalom\"@he", None).unwrap();

        let believed = rudof.triples(None, None, Some(triple_term), None, None).unwrap();
        assert_eq!(believed.triples.len(), 1, "{believed:?}");
        assert_eq!(believed.triples[0].subject, "<http://example.org/bob>");
        assert_eq!(
            believed.triples[0].object,
            "<<( <http://example.org/alice> <http://example.org/name> \"Alice\" )>>"
        );

        let greetings = rudof.triples(None, Some(":greeting"), None, None, None).unwrap();
        assert_eq!(greetings.triples.len(), 2, "{greetings:?}");
        let directional = rudof
            .triples(None, None, Some("\"Shalom\"@he--rtl"), None, None)
            .unwrap();
        assert_eq!(directional.triples.len(), 1, "{directional:?}");

        rudof.remove_triple(":bob", ":believes", triple_term, None).unwrap();
        assert!(
            rudof
                .triples(None, None, Some(triple_term), None, None)
                .unwrap()
                .triples
                .is_empty()
        );

        // A triple term is an object: RDF 1.2 gives it no other position.
        let err = rudof.add_triple(triple_term, ":said", ":bob", None).unwrap_err();
        assert!(err.to_string().contains("cannot be the subject"), "{err}");
    }

    /// What `triples` returns is what `addTriple` and `removeTriple` read, so a triple read
    /// from the graph goes back into them unedited, in either IRI mode.
    #[test]
    fn the_terms_of_a_triple_go_back_into_the_triple_api() {
        for strict_iris in [None, Some(true)] {
            let mut rudof = session_with_data();
            rudof
                .add_triple(":alice", ":greeting", "\"Shalom\"@he--rtl", None)
                .unwrap();
            rudof
                .add_triple(":bob", ":believes", "<<( :alice :name \"Alice\" )>>", None)
                .unwrap();
            let read = rudof.triples(None, None, None, None, None).unwrap().triples;

            for triple in &read {
                rudof
                    .remove_triple(&triple.subject, &triple.predicate, &triple.object, strict_iris)
                    .unwrap_or_else(|e| panic!("{triple:?} was not accepted back: {e:?}"));
            }
            assert!(rudof.triples(None, None, None, None, None).unwrap().triples.is_empty());

            for triple in &read {
                rudof
                    .add_triple(&triple.subject, &triple.predicate, &triple.object, strict_iris)
                    .unwrap_or_else(|e| panic!("{triple:?} was not accepted back: {e:?}"));
            }
            assert_eq!(
                rudof.triples(None, None, None, None, None).unwrap().triples.len(),
                read.len()
            );
        }
    }

    #[test]
    fn staging() {
        let mut rudof = session_with_data();
        let count = |rudof: &Session| rudof.triples(None, None, None, None, None).unwrap().triples.len();
        let before = count(&rudof);

        let delta = [
            (":carol".to_owned(), ":name".to_owned(), "\"Carol\"".to_owned()),
            (":carol".to_owned(), ":knows".to_owned(), ":alice".to_owned()),
        ];

        // Staged, then discarded: the data goes back to what it was.
        assert_eq!(rudof.begin_staging().unwrap(), 1);
        rudof.add_triples(&delta, None).unwrap();
        assert_eq!(count(&rudof), before + 2);
        rudof.rollback_staging().unwrap();
        assert_eq!(count(&rudof), before);
        assert_eq!(rudof.staging_depth(), 0);

        // Staged, then kept.
        rudof.begin_staging().unwrap();
        rudof.add_triples(&delta, None).unwrap();
        rudof.remove_triples(&delta[1..], None).unwrap();
        rudof.commit_staging().unwrap();
        assert_eq!(count(&rudof), before + 1);
        assert_eq!(rudof.staging_depth(), 0);

        // Closing a frame that is not open is an error, not a panic.
        let err = rudof.commit_staging().unwrap_err();
        assert!(err.to_string().contains("No staging frame is open"), "{err}");
    }

    #[test]
    fn node_neighborhood() {
        let rudof = session_with_data();
        let neighborhood = rudof.node_neighborhood(":alice", None, None, None, None, None).unwrap();
        assert!(!neighborhood.truncated);
        assert_eq!(neighborhood.arcs.len(), 3, "{neighborhood:?}");
        let knows = neighborhood
            .arcs
            .iter()
            .find(|arc| arc.predicate == "http://example.org/knows")
            .unwrap();
        assert_eq!(knows.direction, "outgoing");
        assert_eq!(knows.depth, 1);
        assert_eq!(knows.neighbor, "http://example.org/bob");

        let limited = rudof
            .node_neighborhood(":alice", None, None, None, None, Some(1))
            .unwrap();
        assert_eq!(limited.arcs.len(), 1);
        assert!(limited.truncated);

        // Predicates are written as in the command line: prefixed names or <IRI>s.
        let names = [":name".to_owned()];
        let only_names = rudof
            .node_neighborhood(":alice", Some(&names), None, None, None, None)
            .unwrap();
        assert_eq!(only_names.arcs.len(), 1, "{only_names:?}");
    }

    // Materialization with the ShEx Map extension

    #[test]
    fn materialize_after_validation() {
        let schema = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix Map: <http://shex.io/extensions/Map/>
:Person { :name xsd:string %Map:{ <http://example.org/vars/name> %} }
"#;
        let mut rudof = session_with_data();
        rudof.read_shex(schema, None, None, None).unwrap();
        rudof.read_shapemap(":alice@:Person", None, None, None).unwrap();
        assert!(rudof.validate_shex(false, None, false).unwrap().conforms);
        let graph = rudof.materialize(Some("ntriples"), None).unwrap();
        assert!(graph.contains("\"Alice\""), "{graph}");
        assert!(graph.contains("<http://example.org/name>"), "{graph}");
    }

    // ShEx checks and external resolvers

    #[test]
    fn check_shex() {
        let rudof = Session::new(None);
        let check = rudof.check_shex(SHEX_SCHEMA, None, None).unwrap();
        assert!(check.valid, "{check:?}");
        // A malformed schema is reported as invalid or as a ShEx error.
        match rudof.check_shex("prefix : <http://example.org/> :S { :p @:Missing }", None, None) {
            Ok(check) => assert!(!check.valid, "{check:?}"),
            Err(e) => assert_eq!(e.name(), "ShExError", "{e}"),
        }
    }

    // ShExPath

    /// Part of the example schema of the ShExPath spec.
    const ISSUE_SCHEMA: &str = r#"
PREFIX : <http://ex.example/ns#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
BASE <http://ex.example/schema>

<#IssueShape> {
  :name xsd:string MINLENGTH 4 ;
  :category ["bug" "feature request"] ;
  $<#reportedBy> :postedBy @<#UserShape>
}

<#UserShape> IRI
"#;

    fn session_with_issue_schema() -> Session {
        let mut rudof = Session::new(None);
        rudof.read_shex(ISSUE_SCHEMA, None, None, None).unwrap();
        rudof
    }

    #[test]
    fn evaluate_shex_path_selects_with_the_schema_prefixes_and_base() {
        let rudof = session_with_issue_schema();
        let matches = rudof.evaluate_shex_path("@<#IssueShape>~:category").unwrap();
        assert_eq!(matches.len(), 1, "{matches:?}");
        assert_eq!(matches[0].location, "/shapes/0/shapeExpr/expression/expressions/1");
        assert_eq!(matches[0].value["predicate"], "http://ex.example/ns#category");
    }

    #[test]
    fn evaluate_shex_path_selects_atomic_values() {
        let rudof = session_with_issue_schema();
        let matches = rudof.evaluate_shex_path("$<#reportedBy>/valueExpr").unwrap();
        assert_eq!(matches.len(), 1, "{matches:?}");
        assert_eq!(matches[0].value, "http://ex.example/schema#UserShape");
    }

    #[test]
    fn evaluate_shex_path_selecting_nothing_is_not_an_error() {
        let rudof = session_with_issue_schema();
        assert!(rudof.evaluate_shex_path("@<#Nope>").unwrap().is_empty());
    }

    #[test]
    fn evaluate_shex_path_errors_are_shex_errors() {
        let rudof = session_with_issue_schema();
        let malformed = rudof.evaluate_shex_path("/shapes/asdf").unwrap_err();
        assert_eq!(malformed.name(), "ShExError", "{malformed}");
        let failed_assertion = rudof
            .evaluate_shex_path("@<#IssueShape>/expression/expressions/*[assert count() = 1]")
            .unwrap_err();
        assert_eq!(failed_assertion.name(), "ShExError", "{failed_assertion}");
        let without_schema = Session::new(None).evaluate_shex_path("/shapes/*").unwrap_err();
        assert_eq!(without_schema.name(), "ShExError", "{without_schema}");
    }

    #[test]
    fn external_resolvers() {
        let resolvers = Session::list_external_resolvers();
        assert!(!resolvers.is_empty());
        assert!(
            resolvers
                .iter()
                .all(|r| !r.name.is_empty() && !r.spec_syntax.is_empty())
        );
        let mut rudof = Session::new(None);
        assert!(rudof.add_external_resolver("no-such-resolver:foo").is_err());
        rudof.clear_external_resolvers();
    }

    // Schema conversion and comparison

    #[cfg(feature = "conversion")]
    #[test]
    fn convert_schemas() {
        let mut rudof = Session::new(None);
        let uml = rudof
            .convert_schemas(SHEX_SCHEMA, "shex", "uml", "shexc", "uml", None, None, None, None, None)
            .unwrap();
        assert!(uml.contains("@startuml"), "{uml}");

        let shacl_shapes = r#"
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:PersonShape a sh:NodeShape ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ] .
"#;
        let shex = rudof
            .convert_schemas(
                shacl_shapes,
                "shacl",
                "shex",
                "turtle",
                "shexc",
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        assert!(shex.contains("PersonShape"), "{shex}");

        let sparql = rudof
            .convert_schemas(
                SHEX_SCHEMA,
                "shex",
                "sparql",
                "shexc",
                "internal",
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        assert!(sparql.to_uppercase().contains("SELECT"), "{sparql}");

        let err = rudof
            .convert_schemas(
                SHEX_SCHEMA,
                "shex",
                "nothing",
                "shexc",
                "turtle",
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap_err();
        assert_eq!(err.name(), "RangeError", "{err}");
    }

    #[cfg(feature = "conversion")]
    #[test]
    fn convert_shacl_to_shex() {
        let mut rudof = Session::new(None);
        // sh:minCount/sh:maxCount are cardinalities, several components are
        // combined with AND and sh:node is a reference to the shape.
        let shacl_shapes = r#"
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:PersonShape a sh:NodeShape ; sh:targetClass :Person ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] ;
  sh:property [ sh:path :knows ; sh:node :PersonShape ] ;
  sh:property [ sh:path :pet ; sh:class :Animal ; sh:node :PetShape ; sh:maxCount 3 ] .
:PetShape a sh:NodeShape ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ] .
"#;
        let shexc = rudof
            .convert_schemas(
                shacl_shapes,
                "shacl",
                "shex",
                "turtle",
                "shexc",
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        // The result is ShExC that can be read again
        let mut other = Session::new(None);
        other.read_shex(&shexc, None, None, None).unwrap();
        let shexj = other.serialize_current_shex(Some("shexj"), None, None).unwrap();
        let json: serde_json::Value = serde_json::from_str(&shexj).unwrap();
        let person = json["shapes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "http://example.org/PersonShape")
            .unwrap_or_else(|| panic!("{shexj}"));
        let constraints = person["shapeExpr"]["expression"]["expressions"].as_array().unwrap();
        let constraint = |p: &str| {
            constraints
                .iter()
                .find(|tc| tc["predicate"] == format!("http://example.org/{p}"))
                .unwrap_or_else(|| panic!("{p}: {shexj}"))
        };
        // ShExJ leaves out the default cardinality, exactly one
        assert_eq!(
            (constraint("name")["min"].as_i64(), constraint("name")["max"].as_i64()),
            (None, None)
        );
        assert_eq!(
            (constraint("knows")["min"].as_i64(), constraint("knows")["max"].as_i64()),
            (Some(0), Some(-1))
        );
        assert_eq!(
            constraint("knows")["valueExpr"],
            "http://example.org/PersonShape",
            "{shexj}"
        );
        assert_eq!(constraint("pet")["valueExpr"]["type"], "ShapeAnd", "{shexj}");
        assert_eq!(constraint("pet")["max"].as_i64(), Some(3));

        // Components that can't be converted yet are errors, not panics (which
        // would abort the wasm module).
        let err = rudof
            .convert_schemas(
                r#"prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
:S a sh:NodeShape ; sh:property [ sh:path :code ; sh:equals :other ] ."#,
                "shacl",
                "shex",
                "turtle",
                "shexc",
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap_err();
        assert!(err.to_string().contains("the constraint equals"), "{err}");

        // SPARQL queries declare the base with BASE
        let sparql = rudof
            .convert_schemas(
                SHEX_SCHEMA,
                "shex",
                "sparql",
                "shexc",
                "internal",
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        assert!(
            !sparql.lines().next().unwrap_or_default().starts_with("http"),
            "{sparql}"
        );
    }

    #[test]
    fn shex_formats_round_trip() {
        let mut rudof = Session::new(None);
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        // ShExJ (also read as json and jsonld, since ShExJ is JSON-LD) and ShExR
        // in any RDF format are read back as the same schema.
        let shexj = rudof.serialize_current_shex(Some("shexj"), None, None).unwrap();
        for (format, input_format) in [
            ("shexj", "shexj"),
            ("shexj", "json"),
            ("shexj", "jsonld"),
            ("turtle", "turtle"),
            ("ntriples", "ntriples"),
            ("rdfxml", "rdfxml"),
        ] {
            let serialized = rudof.serialize_current_shex(Some(format), None, None).unwrap();
            let mut other = Session::new(None);
            other
                .read_shex(&serialized, Some(input_format), None, None)
                .unwrap_or_else(|e| panic!("{format} read as {input_format}: {e}\n{serialized}"));
            let again = other.serialize_current_shex(Some("shexc"), None, None).unwrap();
            assert!(again.contains("Person"), "{format}: {again}");
            // Blank nodes of ShExR are not triple expression labels
            assert!(!again.contains("$_:"), "{format}: {again}");
            if format == "shexj" {
                assert_eq!(other.serialize_current_shex(Some("shexj"), None, None).unwrap(), shexj);
            }
        }
        // Formats that are only written out can't be read: an error, not a panic
        let err = rudof.read_shex("x", Some("plantuml"), None, None).unwrap_err();
        assert!(err.to_string().contains("plantuml"), "{err}");
        // UML diagrams need the `conversion` feature
        #[cfg(feature = "conversion")]
        {
            let uml = rudof.serialize_current_shex(Some("plantuml"), None, None).unwrap();
            assert!(uml.starts_with("@startuml"), "{uml}");
        }
    }

    #[cfg(feature = "conversion")]
    #[test]
    fn convert_targets_and_shapemaps() {
        let mut rudof = Session::new(None);
        let shapemap = "{ FOCUS :age _ }@:Person";
        let shacl = rudof
            .convert_schemas(
                SHEX_SCHEMA,
                "shex",
                "shacl",
                "shexc",
                "turtle",
                None,
                None,
                None,
                None,
                Some(shapemap),
            )
            .unwrap();
        assert!(shacl.contains("sh:targetSubjectsOf :age"), "{shacl}");
        let result = rudof
            .convert_schemas(
                &shacl, "shacl", "shapemap", "turtle", "default", None, None, None, None, None,
            )
            .unwrap();
        assert!(
            result.contains("FOCUS <http://example.org/age> _") && result.contains("@<http://example.org/Person>"),
            "{result}"
        );
        // Both nodes have an age
        rudof.read_data(DATA, None, None, None, None).unwrap();
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        rudof.validate_shex(false, None, false).unwrap();
        let results = rudof.serialize_shex_validation_results(Some("csv"), None).unwrap();
        assert!(results.contains("alice") && results.contains("bob"), "{results}");
    }

    #[cfg(feature = "comparison")]
    #[test]
    fn compare_schemas() {
        let other = r#"
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :email xsd:string }
"#;
        let mut rudof = Session::new(None);
        let comparison = rudof
            .compare_schemas(
                SHEX_SCHEMA,
                other,
                "shex",
                "shex",
                "shexc",
                "shexc",
                None,
                None,
                Some("http://example.org/Person"),
                Some("http://example.org/Person"),
                None,
            )
            .unwrap();
        assert!(comparison.contains("email"), "{comparison}");
    }

    #[cfg(all(feature = "conversion", feature = "dctap"))]
    #[test]
    fn convert_through_coshamo() {
        let yaml = "prefixes: { ex: http://example.org/ }\nshapes: { ex:S: { properties: { ex:p: {} } } }";
        let mut rudof = Session::new(None);
        for (mode, format, expected) in [
            ("shex", "shexc", "ex:p ."),
            ("shacl", "turtle", "sh:path ex:p"),
            ("dctap", "csv", "ex:S,,ex:p,"),
            ("coshamo", "yaml", "ex:S:"),
        ] {
            let result = rudof
                .convert_schemas(yaml, "coshamo", mode, "yaml", format, None, None, None, None, None)
                .unwrap();
            assert!(result.contains(expected), "{result}");
        }
        let shacl = "prefix sh: <http://www.w3.org/ns/shacl#> prefix ex: <http://example.org/> \
                     ex:S a sh:NodeShape ; sh:property [ sh:path ex:p ; sh:minCount 1 ] .";
        let result = rudof
            .convert_schemas(shacl, "shacl", "dctap", "turtle", "csv", None, None, None, None, None)
            .unwrap();
        assert!(result.contains("ex:S,,ex:p,,TRUE,TRUE"), "{result}");
    }

    // DCTAP, rdf-config and service descriptions

    #[cfg(feature = "dctap")]
    #[test]
    fn dctap() {
        let tap = "shapeId,propertyId,mandatory,valueDatatype\nPerson,name,true,xsd:string\n";
        let mut rudof = Session::new(None);
        rudof.read_dctap(tap, Some("csv")).unwrap();
        let serialized = rudof.serialize_dctap(None).unwrap();
        assert!(serialized.contains("name"), "{serialized}");
        #[cfg(feature = "conversion")]
        {
            let shex = rudof
                .convert_schemas(tap, "dctap", "shex", "csv", "shexc", None, None, None, None, None)
                .unwrap();
            assert!(shex.contains("name"), "{shex}");
        }
        rudof.reset_dctap();
        assert!(rudof.serialize_dctap(None).is_err());
    }

    #[cfg(feature = "rdf-config")]
    #[test]
    fn rdf_config() {
        let config = r#"
- Person ex:person1:
  - a: ex:Person
  - rdfs:label:
    - name: "Alice"
"#;
        let mut rudof = Session::new(None);
        rudof.read_rdf_config(config, None).unwrap();
        let serialized = rudof.serialize_rdf_config(Some("yaml")).unwrap();
        assert!(serialized.contains("Person"), "{serialized}");
        rudof.reset_rdf_config();
        assert!(rudof.serialize_rdf_config(None).is_err());
    }

    #[cfg(all(feature = "rdf-config", feature = "conversion"))]
    #[test]
    fn rdf_config_to_shex_and_back() {
        let config = "- Person:\n    - ex:name:\n        - name: Alice\n---\nex: <http://example.org/>\n";
        let mut rudof = Session::new(None);
        let mut convert = |schema: &str, modes: (&str, &str), formats: (&str, &str)| {
            let base = Some("http://example.org/");
            rudof
                .convert_schemas(
                    schema, modes.0, modes.1, formats.0, formats.1, base, None, None, None, None,
                )
                .unwrap()
        };
        let shex = convert(config, ("rdf-config", "shex"), ("yaml", "shexc"));
        assert!(shex.contains("ex:name"), "{shex}");
        let again = convert(&shex, ("shex", "rdf-config"), ("shexc", "yaml"));
        assert!(
            again.starts_with("- Person:\n    - ex:name:\n        - name: Alice\n---\n"),
            "{again}"
        );
    }

    #[cfg(feature = "conversion")]
    #[test]
    fn uml_to_shex() {
        let mut rudof = Session::new(None);
        let mut convert = |schema: &str, modes: (&str, &str), formats: (&str, &str)| {
            rudof
                .convert_schemas(
                    schema, modes.0, modes.1, formats.0, formats.1, None, None, None, None, None,
                )
                .unwrap()
        };
        let uml = convert(SHEX_SCHEMA, ("shex", "uml"), ("shexc", "plantuml"));
        let expected = convert(SHEX_SCHEMA, ("shex", "coshamo"), ("shexc", "yaml"));
        assert_eq!(convert(&uml, ("uml", "coshamo"), ("plantuml", "yaml")), expected);
    }

    #[test]
    fn service_description() {
        let service = r#"
@prefix sd: <http://www.w3.org/ns/sparql-service-description#> .
<http://example.org/sparql> a sd:Service ;
    sd:endpoint <http://example.org/sparql> ;
    sd:supportedLanguage sd:SPARQL11Query .
"#;
        let mut rudof = Session::new(None);
        rudof.read_service_description(service, None, None, None).unwrap();
        let serialized = rudof.serialize_service_description(None).unwrap();
        assert!(serialized.contains("example.org/sparql"), "{serialized}");
        rudof.reset_service_description();
        assert!(rudof.serialize_service_description(None).is_err());
    }

    // Property graph schemas

    #[cfg(feature = "pgschema")]
    #[test]
    fn pgschema_validation() {
        let mut rudof = Session::new(None);
        rudof
            .read_data(
                r#"
(n1 {"Student"}["name": "Alice", "age": 23])
(n2 {"Student"}["name": "Bob", "age": 12])
"#,
                Some("pg"),
                None,
                None,
                None,
            )
            .unwrap();
        rudof
            .read_pgschema(
                r#"
CREATE NODE TYPE ( AdultStudentType: Student {
    name: STRING ,
    age: INTEGER CHECK > 18
})
"#,
                None,
            )
            .unwrap();
        let schema = rudof.serialize_pgschema(None, None).unwrap();
        assert!(schema.contains("Node Types"), "{schema}");
        // Each type is a box with its labels over its properties
        let plantuml = rudof.serialize_pgschema(Some("plantuml"), None).unwrap();
        assert!(plantuml.contains(r#"class "AdultStudentType : Student""#), "{plantuml}");
        assert!(plantuml.contains("age: INTEGER CHECK > 18"), "{plantuml}");
        let page = rudof.serialize_pgschema(Some("html"), Some("cytoscape")).unwrap();
        assert!(page.contains("/cytoscape@"), "{page}");
        assert!(rudof.read_pgschema("CREATE NODE TYPE ( T : A )", Some("svg")).is_err());
        rudof
            .read_typemap("n1: AdultStudentType, n2: AdultStudentType")
            .unwrap();

        let report = rudof.validate_pgschema().unwrap();
        assert!(!report.conforms, "{report:?}");
        assert_eq!(report.entries.len(), 2, "{report:?}");
        assert_eq!(report.violations.len(), 1, "{report:?}");
        assert_eq!(report.violations[0].node_id, "n2");
        assert_eq!(report.violations[0].type_name, "AdultStudentType");
        let json = rudof.serialize_pgschema_validation_results(Some("json")).unwrap();
        assert!(json.contains("n2"), "{json}");
        let csv = rudof.serialize_pgschema_validation_results(Some("csv")).unwrap();
        assert!(csv.contains("n2"), "{csv}");
        // Not implemented: an error, not a panic (which would abort the wasm module)
        let err = rudof
            .serialize_pgschema_validation_results(Some("details"))
            .unwrap_err();
        assert!(err.to_string().contains("details"), "{err}");
        // No terminal colors on wasm (see `session_shacl_workflow`)
        if cfg!(target_family = "wasm") {
            assert!(!csv.contains('\x1b'), "{csv:?}");
        }

        rudof.reset_pgschema_validation();
        assert!(rudof.serialize_pgschema_validation_results(None).is_err());
    }

    // Resets

    #[test]
    fn reset_validation_results() {
        let mut rudof = session_with_data();
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        rudof.read_shapemap(":alice@:Person", None, None, None).unwrap();
        rudof.validate_shex(false, None, false).unwrap();
        rudof.reset_validation_results();
        assert!(rudof.serialize_shex_validation_results(None, None).is_err());
        assert!(rudof.validate_shex(false, None, false).is_err());
    }

    // Operations that need the network, which is not available on wasm

    #[cfg(target_family = "wasm")]
    #[test]
    fn network_operations_on_wasm() {
        let mut rudof = Session::new(None);
        let err = rudof.dereference("http://example.org/alice", None, None).unwrap_err();
        assert_eq!(err.name(), "DataError", "{err}");
        rudof.read_data(DATA, None, None, None, None).unwrap();
        assert!(rudof.list_endpoints().unwrap().is_empty());
    }

    #[cfg(feature = "pgschema")]
    #[test]
    fn pg_data_serialization() {
        let mut rudof = Session::new(None);
        rudof
            .read_data(
                r#"(n2 {Person} [ name: "Bob" ])
(n1 {Person, Student} [ name: "Alice", age: 23 ])
(n1) - (e1 {knows}) -> (n2)"#,
                Some("pg"),
                None,
                None,
                None,
            )
            .unwrap();
        // YARS-PG by default, sorted, and readable again
        let yarspg = rudof.serialize_data(Some("compact"), None, None).unwrap();
        assert_eq!(
            yarspg.trim_end(),
            r#"(n1 {Person, Student} [age: 23, name: "Alice"])
(n2 {Person} [name: "Bob"])
(n1) - (e1 {knows}) -> (n2)"#
        );
        assert_eq!(rudof.serialize_data(None, None, None).unwrap(), yarspg);
        let mut again = Session::new(None);
        again.read_data(&yarspg, Some("pg"), None, None, None).unwrap();
        assert_eq!(again.serialize_data(None, None, None).unwrap(), yarspg);

        let json = rudof.serialize_data(Some("json"), None, None).unwrap();
        assert!(json.contains("\"source\": \"n1\""), "{json}");
        assert!(json.contains("\"Student\""), "{json}");

        // Each node and edge is a box with its labels over its properties
        let plantuml = rudof.serialize_data(Some("plantuml"), None, None).unwrap();
        assert!(plantuml.contains(r#"class "n1 : Person, Student""#), "{plantuml}");
        assert!(plantuml.contains("age: 23\nname: Alice"), "{plantuml}");
        let page = rudof.serialize_data(Some("html"), Some("d3"), None).unwrap();
        assert!(page.contains("e1 : knows"), "{page}");
    }

    #[test]
    fn diff_data_lists_the_triples_only_in_each_graph() {
        let rudof = Session::new(None);
        let bob = "prefix : <http://example.org/> :alice :knows _:b . _:b :name \"Bob\" .";
        let robert = "prefix : <http://example.org/> :alice :knows _:c . _:c :name \"Robert\" .";
        let diff = rudof
            .diff_data(bob, robert, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(diff.relation, "different");
        assert!(diff.exact);
        assert_eq!(
            diff.only_in_first,
            vec!["_:b <http://example.org/name> \"Bob\"".to_owned()]
        );
        assert_eq!(
            diff.only_in_second,
            vec!["_:c <http://example.org/name> \"Robert\"".to_owned()]
        );
        assert_eq!(diff.first_to_second, vec![["_:b".to_owned(), "_:c".to_owned()]]);
        assert!(
            diff.report
                .contains("PREFIX : <http://example.org/>\nOnly in the first graph (1):\n  _:b :name \"Bob\" .\n"),
            "{}",
            diff.report
        );
    }

    #[test]
    fn diff_loaded_data_with_other() {
        let rudof = session_with_data();
        let bigger = format!("{DATA}\n:carol :name \"Carol\" .");
        let diff = rudof.diff_loaded_data(&bigger, None, None, None, None, None).unwrap();
        assert_eq!(diff.relation, "subgraph");
        assert!(diff.only_in_first.is_empty());
        assert_eq!(diff.only_in_second.len(), 1);
    }

    // Interactive diagrams

    const ENGINES: [(&str, &str); 3] = [
        ("d3", "/d3@"),
        ("cytoscape", "/cytoscape@"),
        ("jointjs", "/@joint/core@"),
    ];

    #[test]
    fn serialize_data_as_an_interactive_page() {
        let mut rudof = session_with_data();
        for (engine, library) in ENGINES {
            let html = rudof.serialize_data(Some("html"), Some(engine), None).unwrap();
            assert!(html.starts_with("<!DOCTYPE html>"), "{engine}: {html}");
            assert!(html.contains(library), "{engine} doesn't load {library}");
        }
        let html = rudof.serialize_data(Some("html"), None, None).unwrap();
        assert!(html.contains("/d3@"), "the default engine is D3");
        let err = rudof.serialize_data(Some("html"), Some("mermaid"), None).unwrap_err();
        assert!(err.to_string().contains("mermaid"), "{err}");
    }

    #[test]
    fn serialize_data_with_predicate_nodes() {
        let mut rudof = Session::new(None);
        let data = "prefix : <http://example.org/> :a :p :b ; :q :c . :p :range :D .";
        rudof.read_data(data, None, None, None, None).unwrap();
        for (nodes, expected) in [(None, 0), (Some("none"), 0), (Some("described"), 1), (Some("all"), 3)] {
            let diagram = rudof.serialize_data(Some("plantuml"), None, nodes).unwrap();
            let labels = diagram.lines().filter(|line| line.starts_with("label ")).count();
            assert_eq!(labels, expected, "{nodes:?}: {diagram}");
        }
        let err = rudof.serialize_data(Some("html"), None, Some("some")).unwrap_err();
        assert!(err.to_string().contains("some"), "{err}");
    }

    #[cfg(feature = "conversion")]
    #[test]
    fn serialize_current_shex_as_an_interactive_page() {
        let mut rudof = Session::new(None);
        rudof.read_shex(SHEX_SCHEMA, None, None, None).unwrap();
        for (engine, library) in ENGINES {
            let html = rudof.serialize_current_shex(Some("html"), None, Some(engine)).unwrap();
            assert!(html.starts_with("<!DOCTYPE html>"), "{engine}: {html}");
            assert!(html.contains(library), "{engine} doesn't load {library}");
            assert!(html.contains(r#""label":":Person""#), "{engine}");
        }
    }

    #[cfg(feature = "conversion")]
    #[test]
    fn convert_schemas_to_an_interactive_page() {
        let mut rudof = Session::new(None);
        for (engine, library) in ENGINES {
            let html = rudof
                .convert_schemas(
                    SHEX_SCHEMA,
                    "shex",
                    "uml",
                    "shexc",
                    "html",
                    None,
                    None,
                    None,
                    Some(engine),
                    None,
                )
                .unwrap();
            assert!(html.starts_with("<!DOCTYPE html>"), "{engine}: {html}");
            assert!(html.contains(library), "{engine} doesn't load {library}");
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::{ASTComponent, ASTNodeExpr, ASTNodeShape, ASTShape};
    use crate::ir::{IRComponent, IRSchema, IRShape};
    use crate::rdf::{ShaclParser, ShaclWriter};
    use crate::types::{NodeKind, Severity, Target};
    use rudof_iri::{IriS, iri};
    use rudof_rdf::rdf_core::term::Object;
    use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
    use rudof_rdf::rdf_core::vocabs::ShaclVocab;
    use rudof_rdf::rdf_core::{RDFFormat, SHACLPath};
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

    #[test]
    fn test_language_in() {
        let shape = r#"
            @prefix :    <http://example.org/> .
            @prefix sh:  <http://www.w3.org/ns/shacl#> .
            @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

            :TestShape a sh:NodeShape ;
                sh:targetNode "Hello"@en ;
                sh:languageIn ( "en" "fr" ) .
        "#;

        let shape_id = Object::iri(iri!("http://example.org/TestShape"));
        let graph = OxigraphInMemory::from_str(shape, &RDFFormat::Turtle, None, &ReaderMode::default()).unwrap();
        let ast = ShaclParser::new(graph).parse().unwrap();
        let shape = match ast.get_shape(&shape_id).unwrap() {
            ASTShape::NodeShape(ns) => ns,
            _ => unreachable!(),
        };

        match shape.components().first().unwrap() {
            ASTComponent::LanguageIn(langs) => {
                assert_eq!(langs.len(), 2);
                assert_eq!(langs[0].as_str(), "en");
                assert_eq!(langs[1].as_str(), "fr");
            },
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_name_and_description_of_node_shapes() {
        let shape = r#"
            @prefix :    <http://example.org/> .
            @prefix sh:  <http://www.w3.org/ns/shacl#> .

            :TestShape a sh:NodeShape ; sh:name "Test"@en ; sh:description "A test" .
        "#;

        let shape_id = Object::iri(iri!("http://example.org/TestShape"));
        let graph = OxigraphInMemory::from_str(shape, &RDFFormat::Turtle, None, &ReaderMode::default()).unwrap();
        let ast = ShaclParser::new(graph).parse().unwrap();
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(&IRSchema::compile(&ast).unwrap()).unwrap();
        assert!(ast.get_shape(&shape_id).is_some());
        let mut turtle = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut turtle).unwrap();
        let turtle = String::from_utf8(turtle).unwrap();
        assert!(turtle.contains(r#"sh:name "Test"@en"#), "{turtle}");
        assert!(turtle.contains(r#"sh:description "A test""#), "{turtle}");
    }

    /// Parsing `sh:subsetOf` moves the focus node to the path it points to, and
    /// the component parsers run in sequence over the same focus node. If the
    /// focus is not restored, every component declared after `sh:subsetOf` is
    /// parsed against the wrong node. The W3C test suite does not cover this.
    #[test]
    fn test_subset_of_keeps_the_focus_for_later_components() {
        let shape = r#"
            @prefix :    <http://example.org/> .
            @prefix sh:  <http://www.w3.org/ns/shacl#> .

            :TestShape a sh:NodeShape ;
                sh:property :TestShape-property1 .

            :TestShape-property1
                sh:path :property1 ;
                sh:subsetOf ( :property2 :property3 ) ;
                sh:minCount 1 .
        "#;

        let shape_id = Object::iri(iri!("http://example.org/TestShape-property1"));
        let graph = OxigraphInMemory::from_str(shape, &RDFFormat::Turtle, None, &ReaderMode::default()).unwrap();
        let ast = ShaclParser::new(graph).parse().unwrap();
        let shape = match ast.get_shape(&shape_id).unwrap() {
            ASTShape::PropertyShape(ps) => ps,
            _ => unreachable!(),
        };

        let subset_of = shape
            .components()
            .iter()
            .find_map(|c| match c {
                ASTComponent::SubsetOf(path) => Some(path),
                _ => None,
            })
            .expect("sh:subsetOf component not parsed");
        assert_eq!(
            *subset_of,
            SHACLPath::sequence(vec![
                SHACLPath::iri(iri!("http://example.org/property2")),
                SHACLPath::iri(iri!("http://example.org/property3")),
            ])
        );

        // The component declared after sh:subsetOf must still be parsed
        assert!(
            shape
                .components()
                .iter()
                .any(|c| matches!(c, ASTComponent::MinCount(1))),
            "components parsed after sh:subsetOf were lost: {:?}",
            shape.components()
        );
    }

    #[test]
    fn test_parse_shacl_rdf() {
        let graph = r#"
            @prefix sh: <http://www.w3.org/ns/shacl#> .
            @prefix : <http://example.org/> .

            :Shape a sh:NodeShape ;
                sh:targetClass :TargetClass .
        "#;
        let shape_id = Object::iri(iri!("http://example.org/Shape"));

        let rdf = OxigraphInMemory::from_str(graph, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        let ast = ShaclParser::new(rdf).parse().unwrap();
        let shape = ast.get_shape(&shape_id).unwrap();
        let expected_node_shape = ASTNodeShape::new(shape_id)
            .with_targets(vec![Target::Class(Object::iri(iri!("http://example.org/TargetClass")))]);

        let expected_shape = ASTShape::node_shape(expected_node_shape);
        assert_eq!(*shape, expected_shape);
    }

    fn node_shape_of(shape: &str, id: &str) -> ASTNodeShape {
        let graph = OxigraphInMemory::from_str(shape, &RDFFormat::Turtle, None, &ReaderMode::default()).unwrap();
        let ast = ShaclParser::new(graph).parse().unwrap();

        match ast.get_shape(&Object::iri(iri!(id))).unwrap() {
            ASTShape::NodeShape(ns) => (**ns).clone(),
            _ => unreachable!(),
        }
    }

    /// A plain boolean for `sh:deactivated` is the literal expression case of a
    /// node expression.
    #[test]
    fn test_deactivated_boolean_is_a_literal_expression() {
        let shape = r#"
            @prefix :    <http://example.org/> .
            @prefix sh:  <http://www.w3.org/ns/shacl#> .

            :TestShape a sh:NodeShape ;
                sh:deactivated true .
        "#;

        let shape = node_shape_of(shape, "http://example.org/TestShape");

        match shape.components().first().unwrap() {
            ASTComponent::Deactivated(ASTNodeExpr::Literal(ConcreteLiteral::BooleanLiteral(value))) => {
                assert!(*value)
            },
            other => panic!("expected a literal expression, got {other}"),
        }
    }

    /// A composite node expression is recognized by the `shnex:` property its
    /// blank node is the subject of, recursively.
    #[test]
    fn test_deactivated_nested_node_expression() {
        let shape = r#"
            @prefix :      <http://example.org/> .
            @prefix sh:    <http://www.w3.org/ns/shacl#> .
            @prefix shnex: <http://www.w3.org/ns/shacl-node-expr#> .

            :TestShape a sh:NodeShape ;
                sh:deactivated [ shnex:exists [ shnex:pathValues :property1 ] ] .
        "#;

        let shape = node_shape_of(shape, "http://example.org/TestShape");

        match shape.components().first().unwrap() {
            ASTComponent::Deactivated(ASTNodeExpr::Exists(exists)) => match exists.as_ref() {
                ASTNodeExpr::PathValues { path, focus_node } => {
                    assert_eq!(*path, SHACLPath::iri(iri!("http://example.org/property1")));
                    assert!(focus_node.is_none());
                },
                other => panic!("expected a path values expression, got {other}"),
            },
            other => panic!("expected an exists expression, got {other}"),
        }
    }

    /// Parsing a node expression walks the focus node through the expression
    /// tree. If it is not restored, every component declared after
    /// `sh:deactivated` is parsed against the wrong node — the same hazard as
    /// `test_subset_of_keeps_the_focus_for_later_components`.
    #[test]
    fn test_deactivated_keeps_the_focus_for_later_components() {
        let shape = r#"
            @prefix :      <http://example.org/> .
            @prefix sh:    <http://www.w3.org/ns/shacl#> .
            @prefix shnex: <http://www.w3.org/ns/shacl-node-expr#> .

            :TestShape a sh:NodeShape ;
                sh:deactivated [ shnex:exists [ shnex:pathValues :property1 ] ] ;
                sh:minCount 1 .
        "#;

        let shape = node_shape_of(shape, "http://example.org/TestShape");

        assert!(
            shape
                .components()
                .iter()
                .any(|c| matches!(c, ASTComponent::MinCount(1))),
            "components parsed after sh:deactivated were lost: {:?}",
            shape.components()
        );
    }

    /// Parsing the `sh:ignoredProperties` list must not leave the focus node on
    /// it either, or the components declared after `sh:closed` are lost.
    #[test]
    fn test_ignored_properties() {
        let shape = r#"
            @prefix :    <http://example.org/> .
            @prefix sh:  <http://www.w3.org/ns/shacl#> .

            :TestShape a sh:NodeShape ;
                sh:closed true ;
                sh:ignoredProperties ( :p :q ) ;
                sh:hasValue :a .
        "#;

        let shape = node_shape_of(shape, "http://example.org/TestShape");

        let expected = ASTComponent::Closed {
            is_closed: true,
            by_types: false,
            ignored_properties: [iri!("http://example.org/p"), iri!("http://example.org/q")].into(),
        };
        assert!(shape.components().contains(&expected), "{:?}", shape.components());
        assert!(
            shape
                .components()
                .iter()
                .any(|c| matches!(c, ASTComponent::HasValue(_))),
            "components parsed after sh:ignoredProperties were lost: {:?}",
            shape.components()
        );

        // Not a list, which used to mean no ignored properties
        let err = parse_shapes(&format!(
            "{PATH_PREFIXES}:S a sh:NodeShape ; sh:closed true ; sh:ignoredProperties :p ."
        ))
        .unwrap_err();
        assert!(err.contains("rdf-syntax-ns#first"), "{err}");
    }

    const PATH_PREFIXES: &str = "@prefix : <http://example.org/> .
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n";

    fn parse_shapes(shapes: &str) -> Result<(), String> {
        let graph = OxigraphInMemory::from_str(shapes, &RDFFormat::Turtle, None, &ReaderMode::default())
            .map_err(|e| e.to_string())?;
        ShaclParser::new(graph).parse().map(|_| ()).map_err(|e| e.to_string())
    }

    #[test]
    fn long_alternative_path_is_parsed() {
        let preds: String = (0..5000).map(|i| format!(" :p{i}")).collect();
        parse_shapes(&format!(
            "{PATH_PREFIXES}:S a sh:PropertyShape ; sh:path [ sh:alternativePath ({preds} ) ] ."
        ))
        .unwrap();
    }

    #[test]
    fn shapes_share_one_budget_for_their_paths() {
        // _:l10 is ( _:l9 _:l9 ) down to _:l1 = ( :q :q ), 2047 steps, and 2000 shapes parse it again each
        let mut shapes = format!("{PATH_PREFIXES}_:l1 rdf:first :q ; rdf:rest ( :q ) .\n");
        for n in 2..=10 {
            let m = n - 1;
            shapes.push_str(&format!("_:l{n} rdf:first _:l{m} ; rdf:rest ( _:l{m} ) .\n"));
        }
        for i in 0..2000 {
            shapes.push_str(&format!(":S{i} a sh:PropertyShape ; sh:path _:l10 .\n"));
        }

        let err = parse_shapes(&shapes).unwrap_err();
        assert!(err.contains("steps plus"), "{err}");
    }

    #[test]
    fn node_expressions_take_a_step_per_list_member_and_arc() {
        // _:d0 nests 11 shared shnex:concat, which reach _:x 2048 times
        let mut dag = format!(
            "{PATH_PREFIXES}@prefix shnex: <http://www.w3.org/ns/shacl-node-expr#> .\n\
             :S sh:targetNode :a ; sh:deactivated _:d0 .\n_:d10 shnex:concat ( _:x _:x ) .\n"
        );
        for i in 0..10 {
            dag.push_str(&format!("_:d{i} shnex:concat ( _:d{j} _:d{j} ) .\n", j = i + 1));
        }
        let members: String = (0..200).map(|j| format!(" :v{j}")).collect();
        let arcs: String = (0..200).map(|j| format!(", {j}")).collect();
        for x in [
            format!("_:x rdf:first :v ; rdf:rest ({members} ) ."),
            format!("_:x shnex:exists :p ; :j -1{arcs} ."),
        ] {
            let err = parse_shapes(&format!("{dag}{x}")).unwrap_err();
            assert!(err.contains("steps plus"), "{x}: {err}");
        }
    }

    #[test]
    fn shapes_share_one_budget_for_their_lists() {
        // 400 shapes each read the same 401-member list, 160,400 members in all: more than the free ones and the steps
        let members: String = (0..400).map(|j| format!(" :v{j}")).collect();
        for shape in [
            "sh:targetNode :a ; sh:in _:l",
            "sh:targetNode :a ; sh:languageIn _:l",
            "sh:targetNode :a ; sh:and _:l",
            "sh:targetNode :a ; sh:or _:l",
            "sh:targetNode :a ; sh:xone _:l",
            "sh:targetNode :a ; sh:closed true ; sh:ignoredProperties _:l",
            // Not a shape, but each list is read when looking for the shapes in it
            "sh:or [ rdf:first :v ; rdf:rest _:l ]",
        ] {
            let mut shapes = format!("{PATH_PREFIXES}_:l rdf:first :v ; rdf:rest ({members} ) .\n");
            for i in 0..400 {
                shapes.push_str(&format!(":S{i} {shape} .\n"));
            }

            let err = parse_shapes(&shapes).unwrap_err();
            assert!(err.contains("steps plus"), "{shape}: {err}");
        }
    }

    #[test]
    fn long_lists_are_parsed() {
        let members: String = (0..5000).map(|j| format!(" :v{j}")).collect();
        for list in ["sh:in", "sh:deactivated", "sh:closed true ; sh:ignoredProperties"] {
            parse_shapes(&format!("{PATH_PREFIXES}:S sh:targetNode :a ; {list} ({members} ) .")).unwrap();
        }

        // 200 shapes each read the same 201-member list, 40,200 members in all, within the free ones
        let members: String = (0..200).map(|j| format!(" :v{j}")).collect();
        let shapes: String = (0..200)
            .map(|i| format!(":S{i} sh:targetNode :a ; sh:in _:l .\n"))
            .collect();
        parse_shapes(&format!(
            "{PATH_PREFIXES}_:l rdf:first :v ; rdf:rest ({members} ) .\n{shapes}"
        ))
        .unwrap();
    }

    #[test]
    fn sh_in_is_written_as_a_list() {
        let values = "\"b\"@en 1 :a \"1\"^^:d true 01";
        let schema = compile(&format!("{PATH_PREFIXES}:S sh:targetNode :a ; sh:in ( {values} ) ."));
        let expected = in_values(&schema);
        assert_eq!(expected.len(), 6);

        let turtle = write(&schema);
        assert_eq!(in_values(&compile(&turtle)), expected, "{turtle}");
    }

    #[test]
    fn sh_language_in_is_written_as_a_list() {
        let turtle = write(&compile(&format!(
            "{PATH_PREFIXES}:S sh:targetNode :a ; sh:languageIn ( \"en\" \"fr-BE\" \"*\" \"not a tag\" ) ."
        )));
        let schema = compile(&turtle);
        match schema
            .get_shape(&Object::iri(iri!("http://example.org/S")))
            .unwrap()
            .components()
            .as_slice()
        {
            [IRComponent::LanguageIn(component)] => {
                let langs: Vec<_> = component.langs().iter().map(ToString::to_string).collect();
                assert_eq!(langs, ["en", "fr-BE", "*", "not a tag"], "{turtle}");
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn sh_ignored_properties_is_written_as_a_list() {
        for (properties, expected) in [(":q :p", vec!["p", "q"]), ("", vec![])] {
            let turtle = write(&compile(&format!(
                "{PATH_PREFIXES}:S sh:targetNode :a ; sh:closed true ; sh:ignoredProperties ( {properties} ) ."
            )));
            let schema = compile(&turtle);
            match schema
                .get_shape(&Object::iri(iri!("http://example.org/S")))
                .unwrap()
                .components()
                .as_slice()
            {
                [IRComponent::Closed(closed)] => {
                    let mut ignored: Vec<_> = closed.ignored_properties().iter().map(ToString::to_string).collect();
                    ignored.sort();
                    let expected: Vec<_> = expected.iter().map(|p| format!("http://example.org/{p}")).collect();
                    assert_eq!(ignored, expected, "{turtle}");
                },
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn sh_group_is_read_and_written() {
        let turtle = write(&compile(&format!(
            "{PATH_PREFIXES}:S a sh:PropertyShape ; sh:path :p ; sh:group :g ; sh:order 1 ; sh:minCount 1 ."
        )));
        let schema = compile(&turtle);
        match schema.get_shape(&Object::iri(iri!("http://example.org/S"))).unwrap() {
            IRShape::PropertyShape(shape) => {
                assert_eq!(
                    shape.group(),
                    Some(&Object::iri(iri!("http://example.org/g"))),
                    "{turtle}"
                );
                assert!(shape.order().is_some(), "{turtle}");
                assert_eq!(shape.components().len(), 1, "{turtle}");
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn literals_are_written_with_their_datatype() {
        let turtle = write(&compile(&format!(
            "{PATH_PREFIXES}:S sh:targetNode :a ; sh:minInclusive 1.5 ; sh:maxExclusive \"2020\"^^:year ; sh:hasValue \"b\"@en ."
        )));
        let schema = compile(&turtle);
        let shape = schema.get_shape(&Object::iri(iri!("http://example.org/S"))).unwrap();
        let mut literals: Vec<_> = shape
            .components()
            .iter()
            .map(|component| match component {
                IRComponent::MinInclusive(min) => min.min_inclusive().datatype().to_string(),
                IRComponent::MaxExclusive(max) => max.max_exclusive().datatype().to_string(),
                IRComponent::HasValue(value) => value.value().lang().unwrap().to_string(),
                other => panic!("{other:?}"),
            })
            .collect();
        literals.sort();
        assert_eq!(
            literals,
            [
                "en",
                "http://example.org/year",
                "http://www.w3.org/2001/XMLSchema#decimal"
            ]
        );
    }

    #[test]
    fn property_shapes_of_property_shapes_are_written() {
        let turtle = write(&compile(&format!(
            "{PATH_PREFIXES}:S sh:targetNode :a ; sh:property :P . :P sh:path :p ; sh:property :Q . :Q sh:path :q ."
        )));
        let schema = compile(&turtle);
        match schema.get_shape(&Object::iri(iri!("http://example.org/P"))) {
            Some(IRShape::PropertyShape(ps)) => assert_eq!(ps.property_shapes().len(), 1, "{turtle}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn logical_operators_are_written_as_lists() {
        for operator in ["sh:and", "sh:or", "sh:xone"] {
            let shapes =
                format!(":S sh:targetNode :a ; {operator} ( :T :U :T ) . :T sh:nodeKind sh:IRI . :U sh:class :C .");
            let turtle = write(&compile(&format!("{PATH_PREFIXES}{shapes}")));
            let schema = compile(&turtle);
            let shape = schema.get_shape(&Object::iri(iri!("http://example.org/S"))).unwrap();
            let members = match shape.components().as_slice() {
                [IRComponent::And(and)] => and.shapes().clone(),
                [IRComponent::Or(or)] => or.shapes().clone(),
                [IRComponent::Xone(xone)] => xone.shapes().clone(),
                other => panic!("{operator}: {other:?}"),
            };
            let members = members
                .iter()
                .map(|idx| schema.get_shape_from_idx(idx).unwrap().id().to_string());
            assert_eq!(
                members.collect::<Vec<_>>(),
                ["http://example.org/T", "http://example.org/U", "http://example.org/T"],
                "{operator}"
            );
        }
    }

    #[test]
    fn writes_the_constraints_for_rdf_1_2() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :S a sh:NodeShape ; sh:property :P . :R a sh:NodeShape ; sh:nodeKind sh:TripleTerm .
            :P sh:path :p ; sh:reifierShape :R ; sh:reificationRequired true ; sh:in ( <<( :s :p :o )>> ) .";
        let turtle = write(&compile(shapes));
        let schema = compile(&turtle);
        let shape = schema.get_shape(&Object::iri(iri!("http://example.org/P"))).unwrap();
        let IRShape::PropertyShape(shape) = shape else {
            panic!("{turtle}");
        };
        let reifiers = shape.reifier_info().unwrap_or_else(|| panic!("{turtle}"));
        assert!(reifiers.reification_required());
        let reifier = schema.get_shape_from_idx(&reifiers.reifier_shape()[0]).unwrap();
        assert_eq!(reifier.id().to_string(), "http://example.org/R");
        assert!(matches!(
            reifier.components().as_slice(),
            [IRComponent::NodeKind(kind)] if kind.node_kinds() == [NodeKind::TripleTerm]
        ));
        assert_eq!(in_values(&schema), in_values(&compile(shapes)));
        assert_eq!(in_values(&schema).len(), 1);
    }

    #[test]
    fn writes_the_paths_of_property_pairs() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :P a sh:PropertyShape ; sh:path :p ; sh:equals ( :a :b ) ; sh:disjoint [ sh:inversePath :a ] ; sh:lessThan :a , :b ;
                sh:lessThanOrEquals [ sh:alternativePath ( :a :b ) ] .";
        assert_round_trip(shapes, &[("P", 5)]);
    }

    #[test]
    fn writes_lists_of_classes_datatypes_and_node_kinds() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :S a sh:NodeShape ; sh:class ( :A :B ) ; sh:datatype ( :d1 :d2 ) ; sh:nodeKind ( sh:IRI sh:Literal ) .
            :T a sh:NodeShape ; sh:class :A , :B ; sh:datatype :d1 ; sh:nodeKind sh:IRI .";
        assert_round_trip(shapes, &[("S", 3), ("T", 4)]);
    }

    #[test]
    fn writes_the_constraint_components_of_shacl_1_2() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :A a sh:NodeShape . :B a sh:NodeShape .
            :S a sh:NodeShape ; sh:singleLine true ; sh:minListLength 1 ; sh:maxListLength 2 ; sh:uniqueMembers true ;
                sh:rootClass ( :C :D ) , :C ; sh:uniqueValuesFor ( :p :q ) , :r .";
        assert_round_trip(shapes, &[("S", 8)]);

        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :S a sh:NodeShape ; sh:memberShape :A ; sh:someValue :B .";
        let turtle = write(&compile(shapes));
        for shape in ["A", "B"] {
            let shape = Object::iri(IriS::new_unchecked(&format!("http://example.org/{shape}")));
            assert!(compile(&turtle).get_shape(&shape).is_some(), "{turtle}");
        }
    }

    #[test]
    fn writes_closed_by_types_with_the_class_hierarchy() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
            :S a sh:NodeShape ; sh:closed sh:ByTypes ; sh:ignoredProperties ( :p ) .
            :A a rdfs:Class ; rdfs:subClassOf :B .";
        let turtle = write(&compile(shapes));
        for text in ["sh:closed sh:ByTypes", "rdfs:Class", "rdfs:subClassOf"] {
            let name = text.trim_start_matches("rdfs:");
            assert!(turtle.contains(name), "{name}: {turtle}");
        }
        assert_round_trip(shapes, &[("S", 1)]);

        // Without sh:ByTypes, the classes are not part of the shapes
        let turtle = write(&compile(&shapes.replace("sh:ByTypes", "true")));
        assert!(!turtle.contains("subClassOf"), "{turtle}");
    }

    #[test]
    fn writes_the_annotations_of_constraints() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :S a sh:NodeShape ;
              sh:class :A {| sh:severity sh:Info ; sh:message \"A\"@en |} , :B {| sh:deactivated true |} , :C ;
              sh:property :P {| sh:deactivated true |} .
            :P a sh:PropertyShape ; sh:path :p ;
              sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; sh:qualifiedMinCount 1 {| sh:severity sh:Debug |} .";
        let turtle = write(&compile(shapes));
        for shapes in [shapes, &turtle] {
            let schema = compile(shapes);
            let shape = |name: &str| {
                let id = Object::iri(IriS::new_unchecked(&format!("http://example.org/{name}")));
                schema.get_shape(&id).unwrap().clone()
            };
            let class = |name: &str| {
                let shape = shape("S");
                let position = shape
                    .components()
                    .iter()
                    .position(|c| c.to_string().contains(name))
                    .unwrap();
                let annotations = shape.annotations().of_component(position).to_vec();
                assert!(annotations.len() < 2);
                annotations.into_iter().next()
            };
            let a = class("example.org/A").unwrap();
            assert_eq!(a.severity, Some(Severity::Info), "{turtle}");
            assert_eq!(a.message.unwrap().messages().len(), 1, "{turtle}");
            assert!(a.deactivated.is_none(), "{turtle}");
            assert!(class("example.org/B").unwrap().deactivated.is_some(), "{turtle}");
            assert!(class("example.org/C").is_none(), "{turtle}");
            assert!(shape("S").annotations().of_property_shape(0).is_some(), "{turtle}");
            let minimum = &shape("P").annotations().of_component(0)[0].clone();
            assert_eq!(minimum.parameter, ShaclVocab::sh_qualified_min_count(), "{turtle}");
        }
    }

    #[test]
    fn a_constraint_has_only_one_severity() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            :S a sh:NodeShape ; sh:pattern \"a\" {| sh:severity sh:Info |} ; sh:flags \"i\" {| sh:severity sh:Debug |} .";
        let rdf = OxigraphInMemory::from_str(shapes, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        assert!(ShaclParser::new(rdf).parse().is_err());
    }

    #[test]
    fn writes_the_conditions() {
        let shapes = "PREFIX : <http://example.org/> PREFIX sh: <http://www.w3.org/ns/shacl#>
            PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
            :S a sh:NodeShape ; sh:condition :A , :C ; sh:property [ sh:path :p ; sh:condition :C ] .
            :A a rdfs:Class , sh:NodeShape ; rdfs:subClassOf :B . :B a rdfs:Class , sh:NodeShape .
            :C a sh:NodeShape .";
        let turtle = write(&compile(shapes));
        let schema = compile(&turtle);
        let shape = schema.get_shape(&Object::iri(iri!("http://example.org/S"))).unwrap();
        assert_eq!(shape.conditions().declared().len(), 2, "{turtle}");
        // With the superclass of :A
        assert_eq!(shape.conditions().iter().count(), 3, "{turtle}");
        let property = schema.get_shape_from_idx(&shape.property_shapes()[0]).unwrap();
        assert_eq!(property.conditions().declared().len(), 1, "{turtle}");
    }

    /// Checks that some shapes, with their number of components, are the same after they are written.
    fn assert_round_trip(shapes: &str, expected: &[(&str, usize)]) {
        let components = |schema: &IRSchema, shape: &str| {
            let shape = schema.get_shape(&Object::iri(IriS::new_unchecked(&format!(
                "http://example.org/{shape}"
            ))));
            let mut components: Vec<_> = shape.unwrap().components().iter().map(ToString::to_string).collect();
            components.sort();
            components
        };
        let schema = compile(shapes);
        let turtle = write(&schema);
        let written = compile(&turtle);
        for (shape, n) in expected {
            assert_eq!(components(&schema, shape).len(), *n);
            assert_eq!(components(&written, shape), components(&schema, shape), "{turtle}");
        }
    }

    fn write(schema: &IRSchema) -> String {
        let mut writer: ShaclWriter<OxigraphInMemory> = ShaclWriter::new();
        writer.register(schema).unwrap();
        let mut turtle = Vec::new();
        writer.serialize(&RDFFormat::Turtle, &mut turtle).unwrap();
        String::from_utf8(turtle).unwrap()
    }

    fn compile(shapes: &str) -> IRSchema {
        IRSchema::from_str(shapes, &RDFFormat::Turtle, None, &ReaderMode::default()).unwrap()
    }

    fn in_values(schema: &IRSchema) -> Vec<Object> {
        let components = schema.iter().flat_map(|(_, shape)| shape.components());
        components
            .filter_map(|component| match component {
                IRComponent::In(values) => Some(values.values().clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }
}

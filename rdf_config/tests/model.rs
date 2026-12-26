//! The structure of `model.yaml` and `prefix.yaml`.

#[cfg(test)]
mod tests {
    use indoc::indoc;
    use rdf_config::{Cardinality, Model, ObjectValue, RdfConfigModel, Scalar};

    fn read(source: &str) -> Result<Model, String> {
        let config = RdfConfigModel::from_reader(source.as_bytes(), "test".to_owned()).map_err(|e| e.to_string())?;
        config.model().map_err(|e| e.to_string())
    }

    /// The YAML that rudof writes for this model is the same.
    const ENTRY: &str = indoc! {r#"
    - Entry ex:entry1 <http://example.org/entry2>:
        - a: ex:Entry
        - a:
            - ex:Entry
            - ex:Thing
        - rdfs:label:
            - label: "1"
        - ex:count?:
            - count: 42
        - ex:size*:
            - size: 1.5
        - ex:open+:
            - is_open: true
        - ex:date{2}:
            - date:
                - 2020-05-21
                - 2020-05-22
        - ex:name{3,5}:
            - name: '"hoge"@en'
        - ex:other{2,}:
            - other: OtherEntry
        - ex:unknown:
            - unknown:
        - ex:part:
            - []:
                - ex:start:
                    - start: "yes"
                - ex:next:
                    - []: []
    - OtherEntry []: []
"#};

    #[test]
    fn reads_the_structure() {
        let model = read(ENTRY).unwrap();
        let [entry, other] = &model.subjects[..] else {
            panic!("{model:?}")
        };
        assert_eq!(entry.name.as_deref(), Some("Entry"));
        assert_eq!(entry.examples, ["ex:entry1", "<http://example.org/entry2>"]);
        assert_eq!(other.examples, ["[]"]);
        assert!(other.predicates.is_empty());

        let cardinalities: Vec<_> = entry.predicates.iter().map(|p| p.cardinality).collect();
        let card = |min, max| Some(Cardinality { min, max });
        let expected = [
            None,
            None,
            None,
            card(0, Some(1)),
            card(0, None),
            card(1, None),
            card(2, Some(2)),
            card(3, Some(5)),
            card(2, None),
            None,
            None,
        ];
        assert_eq!(cardinalities, expected);

        let values: Vec<_> = entry.predicates.iter().map(|p| &p.objects[0].value).collect();
        let examples = |scalars: &[Scalar]| ObjectValue::Examples(scalars.to_vec());
        let string = |s: &str| Scalar::String(s.to_owned());
        assert_eq!(*values[0], examples(&[string("ex:Entry")]));
        assert_eq!(*values[2], examples(&[string("1")]));
        assert_eq!(*values[3], examples(&[Scalar::Integer(42)]));
        assert_eq!(*values[4], examples(&[Scalar::Real("1.5".to_owned())]));
        assert_eq!(*values[5], examples(&[Scalar::Boolean(true)]));
        assert_eq!(
            *values[6],
            examples(&["2020-05-21", "2020-05-22"].map(|date| Scalar::Timestamp(date.to_owned())))
        );
        assert_eq!(*values[9], examples(&[]));
        let ObjectValue::BlankNode(predicates) = values[10] else {
            panic!("{:?}", values[10])
        };
        assert_eq!(predicates[0].name, "ex:start");
        assert_eq!(predicates[1].objects[0].value, ObjectValue::BlankNode(Vec::new()));
        assert_eq!(entry.predicates[1].objects.len(), 2);
        assert_eq!(entry.predicates[1].objects[0].name, None);
    }

    #[test]
    fn writes_what_it_reads() {
        assert_eq!(read(ENTRY).unwrap().to_string(), ENTRY);
    }

    #[test]
    fn quotes_the_strings_that_yaml_reads_as_something_else() {
        for text in [
            "",
            " a",
            "a: b",
            "a #b",
            "a:",
            "true",
            "no",
            "12",
            "12:30",
            "- a",
            "\"a\"@en",
            "it's",
            "a\nb\t\"c\"",
            "\\d",
            "ほげ",
            "[]",
            "~",
        ] {
            let mut model = read("- S:\n  - ex:p:\n    - p: x\n").unwrap();
            let value = ObjectValue::Examples(vec![Scalar::String(text.to_owned())]);
            model.subjects[0].predicates[0].objects[0].value = value;
            assert_eq!(read(&model.to_string()).unwrap(), model, "{model}");
        }
    }

    #[test]
    fn quoted_dates_are_strings() {
        let model = read("- S:\n  - ex:p:\n    - a: 2020-05-21\n    - []:\n      - ex:q:\n        - b: '2020-05-22'\n")
            .unwrap();
        let written = model.to_string();
        assert!(written.contains("- a: 2020-05-21\n"), "{written}");
        assert!(written.contains("- b: \"2020-05-22\"\n"), "{written}");
        assert_eq!(read(&written).unwrap(), model);
    }

    #[test]
    fn accepts_the_short_forms_of_the_objects() {
        let list = read("- S:\n  - ex:p:\n    - p: 1.5\n").unwrap();
        let mut scalar = read("- S:\n  - ex:p: 1.5\n").unwrap();
        assert_eq!(scalar.subjects[0].predicates[0].objects[0].name, None);
        scalar.subjects[0].predicates[0].objects[0].name = Some("p".to_owned());
        assert_eq!(scalar, list);
    }

    #[test]
    fn errors_say_where_they_are() {
        for (source, expected) in [
            ("a: b", "Invalid rdf-config model: expected a list of subjects"),
            (
                "- S: text",
                "Invalid rdf-config model in S: expected a list of predicates",
            ),
            (
                "- S:\n  - text",
                "Invalid rdf-config model in S: expected a predicate with its objects",
            ),
            (
                "- S:\n  - ex:p:",
                "Invalid rdf-config model in S, ex:p: there are no objects",
            ),
            (
                "- S:\n  - ex:p{5,2}:\n    - p: 1",
                "Invalid rdf-config model in S, ex:p{5,2}: the minimum is greater than the maximum",
            ),
            (
                "- S:\n  - ex:p{x}:\n    - p: 1",
                "Invalid rdf-config model in S, ex:p{x}: {x} is not a cardinality",
            ),
        ] {
            assert_eq!(read(source).unwrap_err(), expected);
        }
    }

    #[test]
    fn the_prefixes_can_be_a_second_document() {
        let source = "- S:\n    - ex:p:\n        - p: 1\n---\nex: <http://example.org/>\n\"\": http://a.example/\n";
        let config = RdfConfigModel::from_reader(source.as_bytes(), "test".to_owned()).unwrap();
        let ex = ("ex".to_owned(), "http://example.org/".to_owned());
        let empty = (String::new(), "http://a.example/".to_owned());
        assert_eq!(config.prefixes(), [ex.clone(), empty.clone()]);

        let again = RdfConfigModel::from_model(&config.model().unwrap(), config.prefixes().to_vec()).unwrap();
        assert_eq!(again.prefixes(), config.prefixes());
        assert_eq!(again.model().unwrap(), config.model().unwrap());
        assert_eq!(
            again.to_documents().unwrap(),
            "- S:\n    - ex:p:\n        - p: 1\n---\nex: <http://example.org/>\n\"\": <http://a.example/>\n"
        );

        let other = RdfConfigModel::from_reader("- S: []".as_bytes(), "test".to_owned()).unwrap();
        assert!(other.prefixes().is_empty());
        let other = other.with_prefixes("ex: <http://example.org/>").unwrap();
        assert_eq!(other.prefixes(), [ex]);
        assert!(other.with_prefixes("- ex").is_err());
    }

    #[test]
    fn the_last_one_of_the_repeated_prefixes_wins() {
        // YAML has no repeated keys, but the tools of rdf-config accept them
        let source =
            "# prefixes\nex: <http://old.example/>\n\nex: <http://example.org/> # new\n\"\": <http://a.example/#>\n";
        let config = RdfConfigModel::from_reader("- S: []".as_bytes(), "test".to_owned()).unwrap();
        let ex = ("ex".to_owned(), "http://example.org/".to_owned());
        let empty = (String::new(), "http://a.example/#".to_owned());
        assert_eq!(config.with_prefixes(source).unwrap().prefixes(), [ex, empty]);
    }
}

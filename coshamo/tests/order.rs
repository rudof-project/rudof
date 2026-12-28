//! The conversions keep the order of the schema, although it is not part of the equality.

#[cfg(test)]
mod tests {
    use coshamo::{CoShaMo, ConversionOptions, ShEx2CoShaMo, Shacl2CoShaMo, coshamo2shacl, coshamo2shex};
    use rudof_iri::IriS;
    use shacl::ir::IRSchema;
    use shex_ast::{Schema, ShExParser};

    const SHEX: &str = "
        prefix : <http://example.org/>
        prefix xsd: <http://www.w3.org/2001/XMLSchema#>
        :Person EXTRA a {
          a [ :Person ] ;
          :name xsd:string ;
          :unit [ :m :cm :km ] ;
          ( :z . | :b xsd:string ) ;
          :id xsd:string OR xsd:integer ;
          :age xsd:integer ?
        }";

    fn from_shex(source: &str) -> CoShaMo {
        let schema: Schema = ShExParser::parse(source, None, &IriS::new_unchecked("http://example.org/")).unwrap();
        ShEx2CoShaMo::new(ConversionOptions::new()).convert(&schema).unwrap()
    }

    /// The names of the text, in their order.
    fn names(text: &str, names: &[&str]) -> Vec<String> {
        let mut found: Vec<_> = names
            .iter()
            .filter_map(|name| Some((text.find(name)?, (*name).to_owned())))
            .collect();
        found.sort();
        found.into_iter().map(|(_, name)| name).collect()
    }

    const PERSON: [&str; 7] = ["type", ":name", ":unit", ":z", ":b", ":id", ":age"];

    fn body(text: &str) -> &str {
        text.split_once(":Person").unwrap().1
    }

    #[test]
    fn shex_keeps_the_order() {
        let shex = coshamo2shex(&from_shex(SHEX)).unwrap();
        let text = shex_text(&shex);
        assert_eq!(names(body(&text), &PERSON), PERSON, "{text}");
        assert_eq!(names(&text, &[":m ", ":cm", ":km"]), [":m ", ":cm", ":km"], "{text}");
        assert!(text.contains("xsd:string OR xsd:integer"), "{text}");
    }

    #[test]
    fn yaml_keeps_the_order() {
        let coshamo = from_shex(SHEX);
        let yaml = coshamo.to_yaml();
        let again = CoShaMo::from_yaml(&yaml).unwrap();
        assert_eq!(again.to_yaml(), yaml);
        let text = shex_text(&coshamo2shex(&again).unwrap());
        assert_eq!(names(body(&text), &PERSON), PERSON, "{yaml}\n{text}");
        // The key is only for the shapes that need it
        let simple = from_shex("prefix : <http://example.org/>\n:S { :b . ; :a . }").to_yaml();
        assert!(!simple.contains("order"), "{simple}");
    }

    #[test]
    fn shacl_has_the_order_in_sh_order() {
        let shacl = coshamo2shacl(&from_shex(SHEX)).unwrap();
        let again = Shacl2CoShaMo::new(ConversionOptions::new()).convert(&shacl).unwrap();
        let text = shex_text(&coshamo2shex(&again).unwrap());
        let order = ["type", ":name", ":unit", ":id", ":age"];
        assert_eq!(names(body(&text), &order), order, "{text}");
        assert_eq!(names(&text, &[":m ", ":cm", ":km"]), [":m ", ":cm", ":km"], "{text}");
    }

    #[test]
    fn a_shape_without_an_order_has_no_sh_order() {
        let orders = |shacl: &IRSchema| {
            let shapes = shacl.iter().filter_map(|(_, shape)| match shape {
                shacl::ir::IRShape::PropertyShape(ps) => Some(ps.order().map(ToString::to_string)),
                shacl::ir::IRShape::NodeShape(_) => None,
            });
            let mut orders: Vec<_> = shapes.collect();
            orders.sort();
            orders
        };
        let two = coshamo2shacl(&from_shex("prefix : <http://e.org/>\n:S { :b . ; :a . }")).unwrap();
        assert_eq!(orders(&two), [Some("0".to_owned()), Some("1".to_owned())]);
        let one = coshamo2shacl(&from_shex("prefix : <http://e.org/>\n:S { :b . }")).unwrap();
        assert_eq!(orders(&one), [None]);
    }

    #[test]
    fn the_order_is_not_part_of_the_equality() {
        let reversed = "
        prefix : <http://example.org/>
        prefix xsd: <http://www.w3.org/2001/XMLSchema#>
        :Person EXTRA a {
          :age xsd:integer ? ;
          :id xsd:integer OR xsd:string ;
          ( :b xsd:string | :z . ) ;
          :unit [ :km :m :cm ] ;
          :name xsd:string ;
          a [ :Person ]
        }";
        assert_eq!(from_shex(SHEX).shapes(), from_shex(reversed).shapes());
    }

    #[test]
    fn a_conjunction_keeps_its_order() {
        for source in [
            "{ :p . } AND @:T",
            "@:T AND { :p . }",
            "IRI AND @:T AND { :p . }",
            "@:B OR @:A",
            "(@:B OR @:A) AND IRI AND NOT @:T",
        ] {
            let schema =
                format!("prefix : <http://example.org/>\n:S {source}\n:T {{ :q . }}\n:A {{ :q . }}\n:B {{ :q . }}");
            let coshamo = from_shex(&schema);
            let text = shex_text(&coshamo2shex(&coshamo).unwrap());
            let again = CoShaMo::from_yaml(&coshamo.to_yaml()).unwrap();
            assert_eq!(shex_text(&coshamo2shex(&again).unwrap()), text, "{}", coshamo.to_yaml());
            let compact = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(compact(&text).contains(&format!(":S {source}")), "{source}\n{text}");
        }
    }

    /// The YAML syntax can write every order.
    #[test]
    fn yaml_is_stable_in_the_test_suite() {
        let mut count = 0;
        for entry in std::fs::read_dir("tests/suite").unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "shex") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            let Ok(schema) = ShExParser::parse(&source, None, &IriS::new_unchecked("http://example.org/")) else {
                continue;
            };
            let Ok(coshamo) = ShEx2CoShaMo::new(ConversionOptions::new()).convert(&schema) else {
                continue;
            };
            let yaml = coshamo.to_yaml();
            assert_eq!(CoShaMo::from_yaml(&yaml).unwrap().to_yaml(), yaml, "{}", path.display());
            count += 1;
        }
        assert!(count > 100, "{count}");
    }

    fn shex_text(schema: &Schema) -> String {
        shex_ast::ShExFormatter::default()
            .without_colors()
            .format_schema(schema)
    }
}

use super::{UiItem, presentation_order, role_precedence, table_columns};
use oxrdf::{NamedNode, Term};
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_core::vocabs::ShaclUiVocab;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

const PREFIXES: &str = "prefix : <http://e.org/>
    prefix sh: <http://www.w3.org/ns/shacl#>
    prefix shui: <http://www.w3.org/ns/shacl-ui/>
    prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>
    ";

fn graph(shapes: &str) -> OxigraphInMemory {
    let shapes = format!("{PREFIXES}{shapes}");
    OxigraphInMemory::from_str(&shapes, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
}

fn iri(name: &str) -> Term {
    NamedNode::new_unchecked(format!("http://e.org/{name}")).into()
}

fn name(term: &Term) -> String {
    let term = term.to_string();
    term.trim_matches(['<', '>'])
        .trim_start_matches("http://e.org/")
        .to_owned()
}

/// The items in one line, such as `a G(b c) d`.
fn show(items: &[UiItem<Term>]) -> String {
    let show_item = |item: &UiItem<Term>| match item {
        UiItem::Property(property) => name(property),
        UiItem::Group { group, members } => format!("{}({})", name(group), show(members)),
    };
    items.iter().map(show_item).collect::<Vec<_>>().join(" ")
}

fn presentation(shapes: &str) -> String {
    show(&presentation_order(&graph(shapes), &iri("S")).unwrap())
}

#[test]
fn the_order_is_numeric_and_the_groups_are_members() {
    for (shapes, expected) in [
        ("", ""),
        (
            ":S sh:property :a , :b , :c . :a sh:order 30 . :b sh:order 10.5 . :c sh:order 2 .",
            "c b a",
        ),
        (
            ":S sh:property :a , :b , :c , :d . :a sh:order 1 . :d sh:order 3 . :G sh:order 2 .
             :b sh:group :G ; sh:order 9 . :c sh:group :G ; sh:order -9 .",
            "a G(c b) d",
        ),
    ] {
        assert_eq!(presentation(shapes), expected, "{shapes}");
    }
}

#[test]
fn a_member_without_an_order_is_the_last_one_or_has_the_default_order() {
    let shapes = ":S sh:property :a , :b , :c . :a sh:order 5 . :b sh:order -10 .";
    assert_eq!(presentation(shapes), "b a c");
    let default = ":config a shui:Configuration ; shui:defaultOrder 0 .";
    assert_eq!(presentation(&format!("{shapes} {default}")), "b c a");
}

#[test]
fn the_label_and_then_the_identifier_break_the_ties() {
    // The label is sh:name, or the local name of the path. A group has rdfs:label
    let shapes = r#":S sh:property :p1 , :p2 , :p3 , :p4 , :p5 .
        :p1 sh:path :x ; sh:name "Zoo" . :p2 sh:path <http://e.org/v#Bar> . :p3 sh:path :x ; sh:name "Ant" .
        :p4 sh:path :x ; sh:name "Ant" . :p5 sh:group :G . :G rdfs:label "Cat"@en ."#;
    assert_eq!(presentation(shapes), "p3 p4 p2 G(p5) p1");
}

#[test]
fn groups_can_be_nested() {
    let shapes = ":S sh:property :first , :last , :birth .
        :first sh:order 0 ; sh:group :Name . :last sh:order 1 ; sh:group :Name .
        :birth sh:order 1 ; sh:group :Personal .
        :Name shui:parentGroup :Personal ; sh:order 0 .";
    assert_eq!(presentation(shapes), "Personal(Name(first last) birth)");
    // The parent has no property shapes of its own
    let shapes = ":S sh:property :a . :a sh:group :G . :G shui:parentGroup :H . :H shui:parentGroup :I .";
    assert_eq!(presentation(shapes), "I(H(G(a)))");
}

#[test]
fn a_cycle_of_groups_has_no_parents() {
    let shapes = ":S sh:property :a , :b , :c . :a sh:group :G . :b sh:group :H . :c sh:group :I .
        :G shui:parentGroup :H . :H shui:parentGroup :G .";
    assert_eq!(presentation(shapes), "G(a) H(b) I(c)");
    // :I is not in the cycle, so it keeps its parent
    let shapes = format!("{shapes} :I shui:parentGroup :G .");
    assert_eq!(presentation(&shapes), "G(a I(c)) H(b)");
}

#[test]
fn a_long_chain_of_groups_does_not_overflow_the_stack() {
    let groups: String = (0..5_000)
        .map(|i| format!(":G{i} shui:parentGroup :G{} .\n", i + 1))
        .collect();
    let shapes = graph(&format!(":S sh:property :a . :a sh:group :G0 .\n{groups}"));
    let mut items = presentation_order(&shapes, &iri("S")).unwrap();
    let mut depth = 0;
    while let Some(UiItem::Group { members, .. }) = items.pop() {
        depth += 1;
        items = members;
    }
    assert_eq!(depth, 5_001);
}

#[test]
fn the_shapes_of_a_role_have_a_precedence() {
    let precedence = |shapes: &str| {
        let role: NamedNode = ShaclUiVocab::shui_property_role().into();
        let role = Term::from(NamedNode::new_unchecked(
            role.as_str().replace("propertyRole", "LabelRole"),
        ));
        let shapes = role_precedence(&graph(shapes), &iri("S"), &role).unwrap();
        shapes.iter().map(name).collect::<Vec<_>>().join(" ")
    };
    // The order of the shapes for the presentation is not the one of the roles
    let shapes = ":S sh:property :a , :b , :c , :d , :e .
        :a sh:order 1 ; shui:propertyRole shui:LabelRole .
        :b sh:order 2 ; shui:propertyRole [ shui:propertyRole shui:LabelRole ; sh:order 20 ] .
        :c sh:order 3 ; shui:propertyRole [ shui:propertyRole shui:LabelRole ; sh:order 3 ] .
        :d sh:order 4 ; shui:propertyRole shui:IconRole .
        :other shui:propertyRole shui:LabelRole .";
    assert_eq!(precedence(shapes), "c b a");
    // The same with the annotations of RDF 1.2
    let shapes = ":S sh:property :a , :b , :c . :a shui:propertyRole shui:LabelRole .
        :b shui:propertyRole shui:LabelRole {| sh:order 2 |} .
        :c shui:propertyRole shui:LabelRole {| sh:order 1 |} .";
    assert_eq!(precedence(shapes), "c b a");
}

#[test]
fn the_columns_of_a_table_come_from_the_node_shape() {
    let shapes = graph(
        ":P sh:order 1 ; sh:node :Row . :Row sh:property :a , :b , :c . :a sh:order 3 . :c sh:order 1 .
         :b sh:order 5 ; sh:group :G . :G sh:order 2 .",
    );
    let columns = table_columns(&shapes, &iri("P")).unwrap();
    assert_eq!(columns.iter().map(name).collect::<Vec<_>>(), ["c", "b", "a"]);
    assert!(table_columns(&shapes, &iri("a")).unwrap().is_empty());
}

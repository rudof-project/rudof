//! Diagrams that the tests of several backends share.

use crate::model::{BoxId, Connector, ConnectorKind, Diagram, DiagramBox, Shape, TripleOutline, TripleParts};
use crate::style::{Color, LineStyle, StyleRule, StyleSheet};

/// `:belief reifies <<( :alice :knows <<( :bob :age 23 )>> )>>`, with nested triple boxes.
pub fn nested_triple_diagram() -> Diagram {
    let mut sheet = StyleSheet::new();
    sheet.add_rule(StyleRule::new("asserted").with_line_color(Color::Black));
    sheet.add_rule(
        StyleRule::new("non_asserted")
            .with_line_color(Color::Blue)
            .with_line_style(LineStyle::Dashed),
    );
    let mut diagram = Diagram::new().with_style_sheet(sheet);
    diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, ":belief"));
    diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, ":alice"));
    diagram.add_box(DiagramBox::new(BoxId::new(2), Shape::Rectangle, ":bob"));
    diagram.add_box(DiagramBox::new(BoxId::new(3), Shape::Rectangle, "23"));
    diagram.add_box(
        DiagramBox::triple(
            BoxId::new(4),
            TripleParts::new(BoxId::new(2), ":age", BoxId::new(3)).with_outline(TripleOutline::Cloud),
        )
        .with_stereotype("non_asserted"),
    );
    diagram.add_box(
        DiagramBox::triple(
            BoxId::new(5),
            TripleParts::new(BoxId::new(1), ":knows", BoxId::new(4)).with_predicate_href("http://example.org/knows"),
        )
        .with_stereotype("asserted"),
    );
    diagram
        .add_connector(Connector::new(BoxId::new(0), BoxId::new(5), ConnectorKind::Association).with_label("reifies"));
    diagram
}

/// `:timbl :employer :CERN` and `<< :timbl :award :PA >>`, which share the box of `:timbl`.
/// `:belief` reifies the second triple term.
pub fn shared_subject_diagram() -> Diagram {
    let mut sheet = StyleSheet::new();
    sheet.add_rule(StyleRule::new("asserted").with_line_color(Color::Black));
    sheet.add_rule(
        StyleRule::new("non_asserted")
            .with_line_color(Color::Blue)
            .with_line_style(LineStyle::Dashed),
    );
    let mut diagram = Diagram::new().with_style_sheet(sheet);
    diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, ":timbl"));
    diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, ":CERN"));
    diagram.add_box(DiagramBox::new(BoxId::new(2), Shape::Rectangle, ":PA"));
    diagram.add_box(
        DiagramBox::triple(
            BoxId::new(3),
            TripleParts::new(BoxId::new(0), ":employer", BoxId::new(1)),
        )
        .with_stereotype("asserted"),
    );
    diagram.add_box(
        DiagramBox::triple(
            BoxId::new(4),
            TripleParts::new(BoxId::new(0), ":award", BoxId::new(2))
                .with_predicate_href("http://example.org/award")
                .with_outline(TripleOutline::Cloud),
        )
        .with_stereotype("non_asserted"),
    );
    diagram.add_box(DiagramBox::new(BoxId::new(5), Shape::Rectangle, ":belief"));
    diagram
        .add_connector(Connector::new(BoxId::new(5), BoxId::new(4), ConnectorKind::Association).with_label("reifies"));
    diagram
}

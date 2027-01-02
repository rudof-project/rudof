//! Diagrams that the tests of several backends share.

use crate::model::{
    BoxId, Connector, ConnectorKind, Diagram, DiagramBox, GroupParts, Shape, TripleOutline, TripleParts,
};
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

/// `:timbl :employer :CERN` with two reifiers on the border of its box: one without a name, and `:r2`,
/// which is only the target of a connector.
pub fn attached_diagram() -> Diagram {
    let mut sheet = StyleSheet::new();
    sheet.add_rule(StyleRule::new("reifier").with_background_color(Color::Rgb(0x15, 0x60, 0x82)));
    let mut diagram = Diagram::new().with_style_sheet(sheet);
    for (id, title) in [(0, ":timbl"), (1, ":CERN"), (2, "1984"), (3, ":doc")] {
        diagram.add_box(DiagramBox::new(BoxId::new(id), Shape::Rectangle, title));
    }
    let parts = TripleParts::new(BoxId::new(0), ":employer", BoxId::new(1));
    diagram.add_box(DiagramBox::triple(BoxId::new(4), parts));
    for (id, title) in [(5, " "), (6, ":r2")] {
        diagram.add_box(
            DiagramBox::new(BoxId::new(id), Shape::Hexagon, title)
                .with_stereotype("reifier")
                .with_host(BoxId::new(4)),
        );
    }
    for (source, target, label) in [(5, 2, ":start"), (3, 6, ":mentions")] {
        diagram.add_connector(
            Connector::new(BoxId::new(source), BoxId::new(target), ConnectorKind::Association).with_label(label),
        );
    }
    diagram
}

/// [`shared_subject_diagram`] with a reifier on the border of the triple box that is flat
pub fn attached_to_flat_diagram() -> Diagram {
    let mut diagram = shared_subject_diagram();
    diagram.add_box(DiagramBox::new(BoxId::new(6), Shape::Hexagon, " ").with_host(BoxId::new(4)));
    diagram.add_connector(Connector::new(BoxId::new(6), BoxId::new(2), ConnectorKind::Association));
    diagram
}

/// A group with `:alice :knows :bob`, a triple box and the box `:g` on its border. `:g` joins `:carol`,
/// which is outside.
pub fn group_diagram() -> Diagram {
    let mut sheet = StyleSheet::new();
    sheet.add_rule(StyleRule::new("named_graph").with_background_color(Color::LightGreen));
    let mut diagram = Diagram::new().with_style_sheet(sheet);
    let titles = [(0, ":alice"), (1, ":bob"), (2, ":s"), (3, ":o"), (4, ":carol")];
    for (id, title) in titles {
        diagram.add_box(DiagramBox::new(BoxId::new(id), Shape::Rectangle, title));
    }
    diagram.add_box(DiagramBox::triple(
        BoxId::new(5),
        TripleParts::new(BoxId::new(2), ":p", BoxId::new(3)),
    ));
    let members = [0, 1, 2, 3, 5].map(BoxId::new);
    diagram.add_box(DiagramBox::group(BoxId::new(6), ":g", GroupParts::new(members)).with_stereotype("named_graph"));
    diagram.add_box(DiagramBox::new(BoxId::new(7), Shape::RoundedRectangle, ":g").with_host(BoxId::new(6)));
    for (source, target, label) in [(0, 1, ":knows"), (7, 4, ":creator")] {
        diagram.add_connector(
            Connector::new(BoxId::new(source), BoxId::new(target), ConnectorKind::Association).with_label(label),
        );
    }
    diagram
}

//! Renders a [`Diagram`] to [PlantUML](https://plantuml.com) syntax, and (off `wasm`) to an
//! image by shelling out to `java -jar plantuml.jar`.

use crate::config::{EdgeShape, VizConfig};
use crate::model::{
    BoxId, ClassSkin, Connector, ConnectorKind, Diagram, DiagramBox, Direction, LineType, Nesting, Shape,
    TripleOutline, TripleParts,
};
use crate::render::{DiagramRenderer, RenderError};
use crate::style::{ArrowStyle, LineStyle, StyleRule};
use std::io::Write;

#[cfg(not(target_family = "wasm"))]
use {
    crate::render::{ExternalToolRenderer, ImageFormat},
    std::path::Path,
    std::process::Command,
};

/// Renders a [`Diagram`] to PlantUML text (and, off `wasm`, to an image via `plantuml.jar`).
#[derive(Debug, Clone)]
pub struct PlantUmlBackend {
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    plantuml_path: std::path::PathBuf,
    config: VizConfig,
}

impl PlantUmlBackend {
    /// Creates a backend that will look for a `plantuml.jar` at `plantuml_path` when asked to
    /// render an image. Ignored for text-only rendering.
    pub fn new(plantuml_path: impl Into<std::path::PathBuf>) -> Self {
        PlantUmlBackend {
            plantuml_path: plantuml_path.into(),
            config: VizConfig::default(),
        }
    }

    /// Sets the shape of the edges, the direction and the spacing of the diagrams. PlantUML
    /// always uses a layered layout, so it ignores the layout of `config`.
    #[must_use]
    pub fn with_config(mut self, config: VizConfig) -> Self {
        self.config = config;
        self
    }
}

impl Default for PlantUmlBackend {
    /// A backend with no configured `plantuml.jar` path — usable for text-only [`DiagramRenderer::render`],
    /// but [`ExternalToolRenderer::render_image`] will fail until a real path is set via [`Self::new`].
    fn default() -> Self {
        PlantUmlBackend::new(std::path::PathBuf::new())
    }
}

impl DiagramRenderer for PlantUmlBackend {
    fn render<W: Write>(&self, diagram: &Diagram, writer: &mut W) -> Result<(), RenderError> {
        writeln!(writer, "@startuml")?;
        write_preamble(writer, diagram, &self.config)?;
        write_style_sheet(writer, diagram)?;

        let nesting = diagram.nesting();
        for b in diagram.top_level_boxes(&nesting) {
            write_box(writer, diagram, &nesting, b)?;
        }
        // A flat triple box sits between its subject and its object.
        for b in diagram.boxes().filter(|b| nesting.is_flat(b.id())) {
            if let Some(parts) = b.triple_parts() {
                writeln!(writer, "{} .. {}", parts.subject(), b.id())?;
                writeln!(writer, "{} ..> {}", b.id(), parts.object())?;
            }
        }
        for c in diagram.connectors() {
            write_connector(writer, c)?;
        }

        writeln!(writer, "@enduml")?;
        Ok(())
    }
}

fn write_preamble<W: Write>(writer: &mut W, diagram: &Diagram, config: &VizConfig) -> Result<(), RenderError> {
    for comment in diagram.comments() {
        writeln!(writer, "' {}", comment.replace('\n', " "))?;
    }
    // Without it, a class diagram has only classes
    if diagram.boxes().any(|b| b.shape().is_class()) && diagram.boxes().any(|b| b.shape() != Shape::Class) {
        writeln!(writer, "allowmixing")?;
    }
    if diagram.hide_empty_members() {
        writeln!(writer, "hide empty members")?;
    }
    if let Some(direction) = config.direction.or(diagram.direction()) {
        match direction {
            Direction::LeftToRight => writeln!(writer, "left to right direction")?,
            Direction::TopToBottom => writeln!(writer, "top to bottom direction")?,
        }
    }
    // PlantUML only knows these two line types. The others keep its default splines.
    let line_type = match config.edges {
        Some(EdgeShape::Orthogonal) => LineType::Orthogonal,
        Some(EdgeShape::Polyline) => LineType::Polyline,
        Some(EdgeShape::Straight | EdgeShape::Curved | EdgeShape::Spline) => LineType::Default,
        None => diagram.line_type(),
    };
    match line_type {
        LineType::Orthogonal => writeln!(writer, "skinparam linetype ortho")?,
        LineType::Polyline => writeln!(writer, "skinparam linetype polyline")?,
        LineType::Default => {},
    }
    if let Some(spacing) = config.spacing {
        writeln!(writer, "skinparam nodesep {spacing}")?;
        writeln!(writer, "skinparam ranksep {}", spacing * 3 / 2)?;
    }
    if diagram.hide_circles() {
        writeln!(writer, "hide circles")?;
    }
    if diagram.plain_links() {
        writeln!(writer, "skinparam hyperlinkColor black")?;
        writeln!(writer, "skinparam hyperlinkUnderline false")?;
    }
    if let Some(shadowing) = diagram.shadowing() {
        writeln!(writer, "skinparam shadowing {shadowing}")?;
    }
    if let Some(ClassSkin {
        border_color,
        background_color,
        arrow_color,
    }) = diagram.class_skin()
    {
        writeln!(writer, "skinparam class {{")?;
        writeln!(writer, " BorderColor {}", border_color.name())?;
        writeln!(writer, " BackgroundColor {}", background_color.name())?;
        writeln!(writer, " ArrowColor {}", arrow_color.name())?;
        writeln!(writer, "}}")?;
    }
    Ok(())
}

/// The stereotype of the boxes without a title. PlantUML has no classes without a title, so they
/// are rectangles with the colors of a class.
const UNTITLED: &str = "untitled";

fn write_style_sheet<W: Write>(writer: &mut W, diagram: &Diagram) -> Result<(), RenderError> {
    let has_untitled = diagram.boxes().any(|b| b.shape() == Shape::Untitled);
    if diagram.style_sheet().is_empty() && !has_untitled {
        return Ok(());
    }
    writeln!(writer, "<style>")?;
    if has_untitled {
        let skin = diagram.class_skin().unwrap_or_default();
        let rule = StyleRule::new(UNTITLED)
            .with_background_color(skin.background_color)
            .with_line_color(skin.border_color);
        write_style_rule(writer, &rule)?;
    }
    for rule in diagram.style_sheet().rules() {
        write_style_rule(writer, rule)?;
    }
    writeln!(writer, "</style>")?;
    writeln!(writer, "hide stereotype")?;
    Ok(())
}

fn write_style_rule<W: Write>(writer: &mut W, rule: &StyleRule) -> Result<(), RenderError> {
    writeln!(writer, ".{} {{", rule.name())?;
    if let Some(c) = rule.background_color() {
        writeln!(writer, "BackGroundColor {}", c.name())?;
    }
    // PlantUML has no bold outline, so a bold rule doubles the thickness.
    let thickness = match (rule.line_thickness(), rule.line_style()) {
        (t, Some(LineStyle::Bold)) => Some(t.unwrap_or(1).max(1) * 2),
        (t, _) => t,
    };
    if let Some(t) = thickness {
        writeln!(writer, "LineThickness {t}")?;
    }
    if let Some(c) = rule.line_color() {
        writeln!(writer, "LineColor {}", c.name())?;
    }
    match rule.line_style() {
        Some(LineStyle::Dashed) => writeln!(writer, "LineStyle 5-5")?,
        Some(LineStyle::Dotted) => writeln!(writer, "LineStyle 1-3")?,
        Some(LineStyle::Normal | LineStyle::Bold) | None => {},
    }
    if let Some(c) = rule.text_color() {
        writeln!(writer, "FontColor {}", c.name())?;
    }
    if let Some(r) = rule.round_corner() {
        writeln!(writer, "RoundCorner {r}")?;
    }
    writeln!(writer, "}}")?;
    Ok(())
}

/// The predicate of a triple box, with its link.
fn predicate_text(parts: &TripleParts) -> String {
    match parts.predicate_href() {
        Some(href) => format!("[[{href} {}]]", parts.predicate()),
        None => parts.predicate().to_owned(),
    }
}

/// The title of a box, with its link.
fn title_text(b: &DiagramBox) -> String {
    match b.href() {
        Some(href) => format!("[[{href} {}]]", b.title()),
        None => b.title().to_owned(),
    }
}

/// Writes the boxes on the border of the triple or group box `host` as ports. PlantUML draws every port as a
/// square, with its title outside.
fn write_ports<W: Write>(writer: &mut W, diagram: &Diagram, host: BoxId) -> Result<(), RenderError> {
    for b in diagram.attached_boxes(host) {
        // An input port is on the side of the arrows that arrive, and an output port on the other side
        let is_source = diagram.connectors().any(|c| c.source() == b.id());
        let is_input = !is_source && diagram.connectors().any(|c| c.target() == b.id());
        let keyword = if is_input { "portin" } else { "portout" };
        let stereotype = b.stereotype().map(|s| format!(" <<{s}>>")).unwrap_or_default();
        writeln!(writer, "{keyword} \"{}\"{stereotype} as {}", title_text(b), b.id())?;
    }
    Ok(())
}

fn write_box<W: Write>(
    writer: &mut W,
    diagram: &Diagram,
    nesting: &Nesting,
    b: &DiagramBox,
) -> Result<(), RenderError> {
    let stereotype = b.stereotype().map(|s| format!(" <<{s}>>")).unwrap_or_default();
    let keyword = match b.shape() {
        Shape::Cloud => "cloud",
        Shape::Class => "class",
        Shape::Rectangle | Shape::Untitled | Shape::RoundedRectangle => "rectangle",
        Shape::Hexagon => "hexagon",
        Shape::Barrel => "storage",
        Shape::Ellipse => "usecase",
        Shape::Text => "label",
        Shape::Triple | Shape::Group => match b.outline().unwrap_or_default() {
            TripleOutline::Rectangle => "rectangle",
            TripleOutline::Cloud => "cloud",
        },
    };
    match b.shape() {
        Shape::Triple if nesting.is_flat(b.id()) => {
            if let Some(parts) = b.triple_parts() {
                write!(
                    writer,
                    "{keyword} \"{}\"{stereotype} as {}",
                    predicate_text(parts),
                    b.id()
                )?;
                if diagram.attached_boxes(b.id()).next().is_some() {
                    writeln!(writer, " {{")?;
                    write_ports(writer, diagram, b.id())?;
                    write!(writer, "}}")?;
                }
                writeln!(writer)?;
            }
        },
        Shape::Triple => {
            // A container with the subject, the object and a horizontal arrow between them.
            writeln!(writer, "{keyword} \" \"{stereotype} as {} {{", b.id())?;
            if let Some(parts) = b.triple_parts() {
                for part in [parts.subject(), parts.object()] {
                    if let Some(inner) = diagram.get_box(part) {
                        write_box(writer, diagram, nesting, inner)?;
                    }
                }
                writeln!(
                    writer,
                    "{} -> {} : {}",
                    parts.subject(),
                    parts.object(),
                    predicate_text(parts)
                )?;
            }
            write_ports(writer, diagram, b.id())?;
            writeln!(writer, "}}")?;
        },
        Shape::Group => {
            writeln!(writer, "{keyword} \" \"{stereotype} as {} {{", b.id())?;
            for inner in diagram.held_boxes(nesting, b.id()) {
                write_box(writer, diagram, nesting, inner)?;
            }
            write_ports(writer, diagram, b.id())?;
            writeln!(writer, "}}")?;
        },
        Shape::Class => {
            let href = b.href().map(|h| format!(" [[{h} {}]]", b.title())).unwrap_or_default();
            writeln!(writer, "{keyword} \"{}\" as {}{stereotype}{href} {{", b.title(), b.id())?;
            for (i, compartment) in b.compartments().iter().enumerate() {
                if !b.separators() {
                    writeln!(writer, "{compartment}")?;
                    writeln!(writer, "--")?;
                    continue;
                }
                if i > 0 {
                    writeln!(writer, "--")?;
                }
                for line in compartment.lines() {
                    // PlantUML takes a line with parentheses as a method, and moves it
                    let kind = if line.contains('(') { "{field} " } else { "" };
                    writeln!(writer, "{kind}{line}")?;
                }
            }
            writeln!(writer, "}}")?;
        },
        Shape::Untitled => {
            writeln!(writer, "{keyword} {} <<{UNTITLED}>> [", b.id())?;
            // PlantUML does not accept an empty box
            let empty = b.compartments().is_empty().then_some(" ");
            let compartments = b.compartments().iter().map(String::as_str).chain(empty);
            writeln!(writer, "{}", compartments.collect::<Vec<_>>().join("\n----\n"))?;
            writeln!(writer, "]")?;
        },
        Shape::Rectangle
        | Shape::Cloud
        | Shape::Hexagon
        | Shape::Barrel
        | Shape::Ellipse
        | Shape::RoundedRectangle
        | Shape::Text => {
            writeln!(writer, "{keyword} \"{}\"{stereotype} as {}", title_text(b), b.id())?;
        },
    }
    Ok(())
}

fn write_connector<W: Write>(writer: &mut W, c: &Connector) -> Result<(), RenderError> {
    match c.kind() {
        ConnectorKind::Generalization => {
            writeln!(writer, "{} -|> {}", c.source(), c.target())?;
        },
        ConnectorKind::Association | ConnectorKind::Line => {
            let arrow = if c.kind() == ConnectorKind::Line { "--" } else { "-->" };
            let label = c
                .label()
                .filter(|label| !label.is_empty())
                .map(|label| format!(" : {label}"))
                .unwrap_or_default();
            if let Some(decoration) = c.target_decoration() {
                let style = c.style().map(|style| format!(" {}", arrow_style_plantuml(style)));
                let style = style.unwrap_or_default();
                writeln!(
                    writer,
                    "{} {arrow} \"{decoration}\" {}{style}{label}",
                    c.source(),
                    c.target()
                )?;
            } else if let Some(style) = c.style() {
                writeln!(
                    writer,
                    "{}{arrow}{} {}{label}",
                    c.source(),
                    c.target(),
                    arrow_style_plantuml(style)
                )?;
            } else {
                writeln!(writer, "{} {arrow} {}{label}", c.source(), c.target())?;
            }
        },
    }
    Ok(())
}

/// PlantUML does not accept `#` before a color in the style of an arrow.
fn arrow_color(color: crate::Color) -> String {
    color.name().trim_start_matches('#').to_lowercase()
}

fn arrow_style_plantuml(style: &ArrowStyle) -> String {
    format!(
        "#line:{};{}text:{}",
        arrow_color(style.line_color()),
        line_style_plantuml(style.line_thickness()),
        arrow_color(style.text_color())
    )
}

fn line_style_plantuml(style: LineStyle) -> &'static str {
    match style {
        LineStyle::Bold => "line.bold;",
        LineStyle::Normal => "",
        LineStyle::Dashed => "line.dashed;",
        LineStyle::Dotted => "line.dotted;",
    }
}

#[cfg(not(target_family = "wasm"))]
impl ExternalToolRenderer for PlantUmlBackend {
    fn build_command(&self, source_file: &Path, out_dir: &Path, format: ImageFormat) -> Result<Command, RenderError> {
        if !self.plantuml_path.exists() {
            return Err(RenderError::ExternalResourceMissing {
                path: self.plantuml_path.display().to_string(),
                error: "file does not exist".to_owned(),
                env_var: "PLANTUML".to_owned(),
            });
        }
        check_java_installed()?;
        check_plantuml_jar(&self.plantuml_path)?;

        let out_param = match format {
            ImageFormat::Png => "-png",
            ImageFormat::Svg => "-svg",
        };
        let mut command = Command::new("java");
        command.args([
            "-jar",
            &self.plantuml_path.display().to_string(),
            "-o",
            &out_dir.display().to_string(),
            out_param,
            "--verbose",
            &source_file.display().to_string(),
        ]);
        Ok(command)
    }

    fn output_file_name(&self, format: ImageFormat) -> &'static str {
        match format {
            ImageFormat::Png => "diagram.png",
            ImageFormat::Svg => "diagram.svg",
        }
    }
}

#[cfg(not(target_family = "wasm"))]
fn check_java_installed() -> Result<(), RenderError> {
    let output = Command::new("java")
        .arg("-version")
        .output()
        .map_err(|e| RenderError::ExternalToolUnavailable {
            tool: "java".to_owned(),
            error: e.to_string(),
        })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(RenderError::ExternalToolUnavailable {
            tool: "java".to_owned(),
            error: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }
}

#[cfg(not(target_family = "wasm"))]
fn check_plantuml_jar(path: &Path) -> Result<(), RenderError> {
    let mut command = Command::new("java");
    command.args(["-jar", &path.display().to_string(), "-version"]);
    let output = command.output().map_err(|e| RenderError::ExternalToolUnavailable {
        tool: "java -jar plantuml.jar -version".to_owned(),
        error: e.to_string(),
    })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(RenderError::ExternalResourceMissing {
            path: path.display().to_string(),
            error: String::from_utf8_lossy(&output.stderr).to_string(),
            env_var: "PLANTUML".to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::fixtures::{
        attached_diagram, attached_to_flat_diagram, group_diagram, nested_triple_diagram, shared_subject_diagram,
    };
    use crate::config::{EdgeShape, VizConfig};
    use crate::model::{BoxId, ClassSkin, Connector, ConnectorKind, Diagram, DiagramBox, Shape};
    use crate::style::{ArrowStyle, Color, LineStyle, StyleRule, StyleSheet};

    fn render_to_string(diagram: &Diagram) -> String {
        let backend = PlantUmlBackend::new("plantuml.jar");
        let mut out = Vec::new();
        backend.render(diagram, &mut out).expect("render should succeed");
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn wraps_output_in_startuml_enduml() {
        let text = render_to_string(&Diagram::new());
        assert!(text.starts_with("@startuml\n"));
        assert!(text.trim_end().ends_with("@enduml"));
    }

    #[test]
    fn renders_a_plain_rectangle_node_with_stereotype_style_sheet() {
        let mut sheet = StyleSheet::new();
        sheet.add_rule(
            StyleRule::new("uri")
                .with_background_color(Color::White)
                .with_line_color(Color::Blue)
                .with_line_thickness(1)
                .with_round_corner(25),
        );
        let mut diagram = Diagram::new().with_style_sheet(sheet);
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Rectangle, "ex:Alice")
                .with_href("http://example.org/Alice")
                .with_stereotype("uri"),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("<style>"));
        assert!(text.contains(".uri {"));
        assert!(text.contains("BackGroundColor White"));
        assert!(text.contains("hide stereotype"));
        assert!(text.contains("rectangle \"[[http://example.org/Alice ex:Alice]]\" <<uri>> as 0"));
    }

    #[test]
    fn renders_a_plain_edge_with_label() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "B"));
        diagram.add_connector(
            Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association).with_label("knows"),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("0 --> 1 : knows"));
    }

    #[test]
    fn an_edge_without_a_label_has_no_colon() {
        // PlantUML rejects a colon that is not followed by a label.
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "B"));
        diagram.add_connector(Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association));

        let text = render_to_string(&diagram);
        assert!(text.contains("0 --> 1\n"), "{text}");
    }

    #[test]
    fn renders_an_edge_with_an_arrow_style_and_no_target_decoration() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Cloud, " "));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Rectangle, "A"));
        let style = ArrowStyle::new()
            .with_line_color(Color::Blue)
            .with_line_thickness(LineStyle::Dashed);
        diagram.add_connector(
            Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association)
                .with_label("subj")
                .with_style(style),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("0-->1 #line:blue;line.dashed;text:black : subj"));
    }

    #[test]
    fn renders_a_class_box_with_compartments_and_a_link_with_cardinality() {
        let mut diagram = Diagram::new()
            .with_hide_empty_members(true)
            .with_hide_circles(true)
            .with_direction(Direction::TopToBottom)
            .with_shadowing(true)
            .with_class_skin(ClassSkin {
                border_color: Color::Black,
                background_color: Color::LightBlue,
                arrow_color: Color::Black,
            });
        diagram.add_box(
            DiagramBox::new(BoxId::new(0), Shape::Class, ":Person")
                .with_stereotype("(S,#FF7700)")
                .with_compartments(vec![":name xsd:string".to_owned()]),
        );
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":Company").with_stereotype("(S,#FF7700)"));
        diagram.add_connector(
            Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association)
                .with_label(":worksFor")
                .with_target_decoration("*"),
        );

        let text = render_to_string(&diagram);
        assert!(text.contains("hide empty members"));
        assert!(text.contains("top to bottom direction"));
        assert!(text.contains("hide circles"));
        assert!(text.contains("skinparam shadowing true"));
        assert!(text.contains("BorderColor Black"));
        assert!(text.contains("BackgroundColor LightBlue"));
        assert!(text.contains(":name xsd:string"));
        assert!(text.contains("--"));
        assert!(text.contains("0 --> \"*\" 1 : :worksFor"));
    }

    #[test]
    fn renders_a_generalization_arrow() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, ":Employee"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":Person"));
        diagram.add_connector(Connector::new(
            BoxId::new(0),
            BoxId::new(1),
            ConnectorKind::Generalization,
        ));

        let text = render_to_string(&diagram);
        assert!(text.contains("0 -|> 1"));
    }

    #[test]
    fn renders_a_triple_box_as_a_container_with_its_subject_and_object() {
        let text = render_to_string(&nested_triple_diagram());
        let expected = "rectangle \" \" <<asserted>> as 5 {
rectangle \":alice\" as 1
cloud \" \" <<non_asserted>> as 4 {
rectangle \":bob\" as 2
rectangle \"23\" as 3
2 -> 3 : :age
}
1 -> 4 : [[http://example.org/knows :knows]]
}
";
        assert!(text.contains(expected), "{text}");
        // The boxes inside a triple box are written once.
        assert_eq!(text.matches("as 2\n").count(), 1, "{text}");
        assert!(text.contains("0 --> 5 : reifies"), "{text}");
    }

    #[test]
    fn a_shared_box_is_written_once_and_the_second_triple_box_is_flat() {
        let text = render_to_string(&shared_subject_diagram());
        assert_eq!(text.matches("\":timbl\" as 0\n").count(), 1, "{text}");
        let nested = "rectangle \" \" <<asserted>> as 3 {
rectangle \":timbl\" as 0
rectangle \":CERN\" as 1
0 -> 1 : :employer
}
";
        assert!(text.contains(nested), "{text}");
        // The flat triple box shows the predicate, and dashed lines join it to its parts.
        assert!(
            text.contains("cloud \"[[http://example.org/award :award]]\" <<non_asserted>> as 4\n"),
            "{text}"
        );
        assert!(text.contains("0 .. 4\n"), "{text}");
        assert!(text.contains("4 ..> 2\n"), "{text}");
        assert!(text.contains("5 --> 4 : reifies"), "{text}");
    }

    #[test]
    fn the_colors_of_an_arrow_do_not_have_a_hash() {
        let style = ArrowStyle::default().with_line_color(Color::Rgb(0xC0, 0, 0));
        assert_eq!(arrow_style_plantuml(&style), "#line:c00000;text:black");
    }

    #[test]
    fn a_connector_can_have_a_decoration_and_a_style() {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Rectangle, "A"));
        let style = ArrowStyle::default().with_line_thickness(LineStyle::Dashed);
        let connector = Connector::new(BoxId::new(0), BoxId::new(0), ConnectorKind::Association)
            .with_target_decoration("*")
            .with_label("p");
        diagram.add_connector(connector.with_style(style));
        let text = render_to_string(&diagram);
        assert!(
            text.contains("0 --> \"*\" 0 #line:black;line.dashed;text:black : p"),
            "{text}"
        );
        assert_eq!(crate::read_plantuml(&text).unwrap().connectors().count(), 1);
    }

    #[test]
    fn renders_the_line_style_of_a_style_rule() {
        let text = render_to_string(&nested_triple_diagram());
        assert!(
            text.contains(".non_asserted {\nLineColor Blue\nLineStyle 5-5\n}"),
            "{text}"
        );
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn build_command_reports_missing_jar_without_needing_java() {
        let backend = PlantUmlBackend::new("/no/such/plantuml.jar");
        let tmp = tempfile::TempDir::new().unwrap();
        let result = backend.build_command(&tmp.path().join("diagram.src"), tmp.path(), ImageFormat::Svg);
        assert!(matches!(result, Err(RenderError::ExternalResourceMissing { .. })));
    }

    fn render_with(config: VizConfig, diagram: &Diagram) -> String {
        let mut out = Vec::new();
        PlantUmlBackend::default()
            .with_config(config)
            .render(diagram, &mut out)
            .unwrap();
        String::from_utf8(out).unwrap()
    }

    fn two_boxes() -> Diagram {
        let mut diagram = Diagram::new();
        diagram.add_box(DiagramBox::new(BoxId::new(0), Shape::Class, ":A"));
        diagram.add_box(DiagramBox::new(BoxId::new(1), Shape::Class, ":B"));
        diagram
            .add_connector(Connector::new(BoxId::new(0), BoxId::new(1), ConnectorKind::Association).with_label(":p"));
        diagram
    }

    #[test]
    fn the_default_config_changes_nothing() {
        let diagram = two_boxes().with_direction(Direction::TopToBottom);
        assert_eq!(render_with(VizConfig::default(), &diagram), render_to_string(&diagram));
    }

    #[test]
    fn the_config_sets_the_direction() {
        let config = VizConfig {
            direction: Some(Direction::LeftToRight),
            ..VizConfig::default()
        };
        let text = render_with(config, &two_boxes().with_direction(Direction::TopToBottom));
        assert!(text.contains("left to right direction"), "{text}");
        assert!(!text.contains("top to bottom direction"), "{text}");
    }

    #[test]
    fn the_config_sets_the_line_type() {
        for (edges, expected) in [
            (EdgeShape::Orthogonal, Some("skinparam linetype ortho")),
            (EdgeShape::Polyline, Some("skinparam linetype polyline")),
            (EdgeShape::Spline, None),
            (EdgeShape::Curved, None),
            (EdgeShape::Straight, None),
        ] {
            let config = VizConfig {
                edges: Some(edges),
                ..VizConfig::default()
            };
            // The config wins over the line type of the diagram.
            let text = render_with(config, &two_boxes().with_line_type(LineType::Orthogonal));
            match expected {
                Some(line) => assert!(text.contains(line), "{edges}: {text}"),
                None => assert!(!text.contains("skinparam linetype"), "{edges}: {text}"),
            }
        }
    }

    #[test]
    fn the_config_sets_the_spacing() {
        let config = VizConfig {
            spacing: Some(40),
            ..VizConfig::default()
        };
        let text = render_with(config, &two_boxes());
        assert!(text.contains("skinparam nodesep 40"), "{text}");
        assert!(text.contains("skinparam ranksep 60"), "{text}");
    }

    #[test]
    fn attached_boxes_are_ports_of_their_triple_box() {
        let text = render_to_string(&attached_diagram());
        let start = text.find("rectangle \" \" as 4 {").unwrap_or_else(|| panic!("{text}"));
        let container = &text[start..start + text[start..].find("\n}").unwrap()];
        assert!(container.contains("portout \" \" <<reifier>> as 5"), "{text}");
        // PlantUML puts these ports at the side of the arrows that arrive
        assert!(container.contains("portin \":r2\" <<reifier>> as 6"), "{text}");
        assert!(text.contains("5 --> 2 : :start"), "{text}");
        assert!(!text.contains("hexagon"), "{text}");
    }

    #[test]
    fn a_flat_triple_box_with_attached_boxes_is_a_container() {
        let text = render_to_string(&attached_to_flat_diagram());
        assert!(
            text.contains(
                "cloud \"[[http://example.org/award :award]]\" <<non_asserted>> as 4 {\nportout \" \" as 6\n}"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_group_is_a_container_with_ports() {
        let text = render_to_string(&group_diagram());
        let expected = "rectangle \" \" <<named_graph>> as 6 {\nrectangle \":alice\" as 0\nrectangle \":bob\" as 1\n\
            rectangle \" \" as 5 {\nrectangle \":s\" as 2\nrectangle \":o\" as 3\n2 -> 3 : :p\n}\nportout \":g\" as 7\n}\n";
        assert!(text.contains(expected), "{text}");
        assert!(text.contains("7 --> 4 : :creator"), "{text}");
    }
}

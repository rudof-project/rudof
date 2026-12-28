//! Reads the subset of PlantUML that [`PlantUmlBackend`](crate::backends::plantuml::PlantUmlBackend)
//! writes for class diagrams.

use crate::backends::markup::strip_links;
use crate::model::{BoxId, Connector, ConnectorKind, Diagram, DiagramBox, Shape};
use crate::render::RenderError;
use std::collections::HashMap;

/// Reads a diagram of classes, operators and connectors from PlantUML.
///
/// The texts of the diagram keep their markup. See [`plain_text`](crate::plain_text). The reader
/// ignores the colors and the settings of the page, and it does not read triple boxes.
pub fn read_plantuml(source: &str) -> Result<Diagram, RenderError> {
    let mut reader = Reader {
        diagram: Diagram::new(),
        ids: HashMap::new(),
        lines: source.lines().enumerate().collect::<Vec<_>>().into_iter(),
    };
    while let Some((number, line)) = reader.lines.next() {
        let line = line.trim();
        if reader.read_line(line).is_none() {
            return Err(RenderError::InvalidPlantUml {
                line: number + 1,
                text: line.to_owned(),
            });
        }
    }
    Ok(reader.diagram)
}

struct Reader<'a> {
    diagram: Diagram,
    ids: HashMap<String, BoxId>,
    lines: std::vec::IntoIter<(usize, &'a str)>,
}

/// The lines that change only the look of the diagram.
const IGNORED: [&str; 10] = [
    "@startuml",
    "@enduml",
    "allowmixing",
    "hide ",
    "show ",
    "title ",
    "left to right direction",
    "top to bottom direction",
    "!theme",
    "scale ",
];

impl<'a> Reader<'a> {
    /// `None` if the line is not in the subset.
    fn read_line(&mut self, line: &'a str) -> Option<()> {
        if line.is_empty() || IGNORED.iter().any(|ignored| line.starts_with(ignored)) {
            return Some(());
        }
        if let Some(comment) = line.strip_prefix('\'') {
            self.diagram.add_comment(comment.trim());
            return Some(());
        }
        if line.starts_with("skinparam ") {
            return if line.ends_with('{') {
                self.lines_until("}").map(drop)
            } else {
                Some(())
            };
        }
        if line == "<style>" {
            return self.lines_until("</style>").map(drop);
        }
        let (keyword, rest) = line.split_once(' ')?;
        let shape = match keyword {
            "class" => Shape::Class,
            "rectangle" => Shape::Rectangle,
            "cloud" => Shape::Cloud,
            "hexagon" => Shape::Hexagon,
            "storage" => Shape::Barrel,
            "usecase" => Shape::Ellipse,
            "label" => Shape::Text,
            _ => return self.read_connector(line),
        };
        self.read_box(shape, rest.trim_start())
    }

    /// The lines before the one that is `end`.
    fn lines_until(&mut self, end: &str) -> Option<Vec<&'a str>> {
        let mut lines = Vec::new();
        for (_, line) in self.lines.by_ref() {
            if line.trim() == end {
                return Some(lines);
            }
            lines.push(line);
        }
        None
    }

    /// Reads what follows the keyword: a title in quotes and a name, or only the name. Then, there
    /// can be a stereotype, a link and a body.
    fn read_box(&mut self, shape: Shape, rest: &'a str) -> Option<()> {
        let (title, mut rest) = match rest.strip_prefix('"') {
            Some(rest) => {
                let (title, rest) = rest.split_once('"')?;
                (Some(title), rest.trim_start())
            },
            None => (None, rest),
        };
        let mut name = None;
        let mut stereotype = None;
        let mut href = None;
        let mut body = None;
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix("<<") {
                let (text, after) = after.split_once(">>")?;
                stereotype = Some(text.trim());
                rest = after;
            } else if let Some(after) = rest.strip_prefix("[[") {
                let (link, after) = after.split_once("]]")?;
                href = Some(link.split_once(' ').map_or(link, |(url, _)| url).to_owned());
                rest = after;
            } else if rest == "{" && shape == Shape::Class {
                body = Some(self.lines_until("}")?);
                rest = "";
            } else if rest == "[" && shape == Shape::Rectangle {
                body = Some(self.lines_until("]")?);
                rest = "";
            } else {
                let (word, after) = rest.split_once(' ').unwrap_or((rest, ""));
                match (word, name) {
                    ("as", None) if title.is_some() => {},
                    (_, None) => name = Some(word),
                    _ => return None,
                }
                rest = after;
            }
            rest = rest.trim_start();
        }
        let name = name.or(title)?;
        let title = title.unwrap_or(name);
        let id = self.box_id(name);
        let mut b = if shape == Shape::Rectangle && body.is_some() {
            DiagramBox::new(id, Shape::Untitled, "")
        } else {
            // The link of a box that is not a class is in its title
            let (_, title_href) = strip_links(title);
            href = href.or(title_href);
            DiagramBox::new(id, shape, title)
        };
        if let Some(stereotype) = stereotype {
            b = b.with_stereotype(stereotype);
        }
        if let Some(href) = href {
            b = b.with_href(href);
        }
        let mut sections = vec![Vec::new()];
        for line in body.unwrap_or_default() {
            let line = line.trim();
            if line == "--" || line == "----" {
                sections.push(Vec::new());
            } else if let Some(section) = sections.last_mut().filter(|_| !line.is_empty()) {
                section.push(line.strip_prefix("{field} ").unwrap_or(line).to_owned());
            }
        }
        self.diagram.add_box(b.with_sections(sections));
        Some(())
    }

    /// The id of the box with a name in the source.
    fn box_id(&mut self, name: &str) -> BoxId {
        let next = BoxId::new(self.ids.len());
        *self.ids.entry(name.to_owned()).or_insert(next)
    }

    /// `a --> "decoration" b #style : label`
    fn read_connector(&mut self, line: &str) -> Option<()> {
        let (ends, label) = match line.split_once(" : ") {
            Some((ends, label)) => (ends, Some(label)),
            None => (line, None),
        };
        let start = ends.find(['-', ' '])?;
        let (source, rest) = ends.split_at(start);
        let rest = rest.trim_start();
        let end = rest.find(|c: char| !matches!(c, '-' | '|' | '>'))?;
        let (arrow, rest) = rest.split_at(end);
        let kind = match arrow {
            "--" => ConnectorKind::Line,
            "-->" | "->" => ConnectorKind::Association,
            "-|>" | "--|>" => ConnectorKind::Generalization,
            _ => return None,
        };
        let rest = rest.trim_start();
        let (decoration, rest) = match rest.strip_prefix('"') {
            Some(rest) => {
                let (decoration, rest) = rest.split_once('"')?;
                (Some(decoration), rest.trim())
            },
            None => (None, rest),
        };
        let (target, style) = rest.split_once(' ').unwrap_or((rest, ""));
        if target.is_empty() || !(style.is_empty() || style.starts_with('#')) {
            return None;
        }
        // PlantUML makes a class for a name without a declaration, which is probably a mistake
        let (source, target) = (*self.ids.get(source)?, *self.ids.get(target)?);
        let mut connector = Connector::new(source, target, kind);
        if let Some(label) = label {
            connector = connector.with_label(label);
        }
        if let Some(decoration) = decoration {
            connector = connector.with_target_decoration(decoration);
        }
        self.diagram.add_connector(connector);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::plantuml::PlantUmlBackend;
    use crate::render::DiagramRenderer;

    fn sample() -> Diagram {
        let id = BoxId::new;
        let mut diagram = Diagram::new().with_hide_empty_members(true);
        diagram.add_comment("prefix ex: <http://e.org/>");
        diagram.add_box(
            DiagramBox::new(id(0), Shape::Class, "ex:S")
                .with_href("http://e.org/S")
                .with_stereotype("undefined")
                .with_sections([
                    vec!["CLOSED".to_owned()],
                    vec!["( ex:p . )".to_owned(), "[ 1 ]".to_owned()],
                ]),
        );
        let lines = [vec!["CLOSED".to_owned()], vec!["ex:p .".to_owned()]];
        diagram.add_box(DiagramBox::new(id(1), Shape::Untitled, "").with_sections(lines));
        diagram.add_box(DiagramBox::new(id(2), Shape::Untitled, ""));
        for (n, shape) in [
            (3, Shape::Hexagon),
            (4, Shape::Barrel),
            (5, Shape::Ellipse),
            (6, Shape::Text),
            (7, Shape::Cloud),
        ] {
            diagram.add_box(DiagramBox::new(id(n), shape, "OR").with_stereotype("or"));
        }
        for (n, kind) in [
            (1, ConnectorKind::Association),
            (2, ConnectorKind::Generalization),
            (3, ConnectorKind::Line),
        ] {
            diagram.add_connector(Connector::new(id(0), id(n), kind));
        }
        let arrow = Connector::new(id(0), id(0), ConnectorKind::Association);
        diagram.add_connector(
            arrow
                .with_label("[[http://e.org/p ex:p]]")
                .with_target_decoration("2-*"),
        );
        diagram
    }

    #[test]
    fn it_reads_what_the_backend_writes() {
        let write = |diagram: &Diagram| {
            let mut out = Vec::new();
            PlantUmlBackend::default().render(diagram, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        let diagram = sample();
        let again = read_plantuml(&write(&diagram)).unwrap();
        assert_eq!(again.comments(), diagram.comments());
        for (b, expected) in again.boxes().zip(diagram.boxes()) {
            assert_eq!((b.shape(), b.title()), (expected.shape(), expected.title()));
            assert_eq!(b.href(), expected.href());
            assert_eq!(b.compartments().concat().trim(), expected.compartments().concat());
        }
        let ends = |d: &Diagram| {
            let ends = d.connectors().map(|c| {
                let texts = (c.label().map(str::to_owned), c.target_decoration().map(str::to_owned));
                let shape = d.get_box(c.target()).map(DiagramBox::shape);
                (c.kind(), shape, texts)
            });
            ends.collect::<Vec<_>>()
        };
        assert_eq!(ends(&again), ends(&diagram));
    }

    #[test]
    fn it_accepts_classes_without_quotes_and_settings() {
        let source = "@startuml\nskinparam class {\n BorderColor Black\n}\n<style>\n.a {\n}\n</style>\n\n\
                      class A\nclass \"B\" {\nx\n}\nA -->B #line:red : p\n@enduml";
        let diagram = read_plantuml(source).unwrap();
        assert_eq!(diagram.boxes().map(DiagramBox::title).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(diagram.connectors().next().and_then(Connector::label), Some("p"));
    }

    #[test]
    fn errors_have_the_line() {
        for (source, line) in [
            ("@startuml\nactor A", 2),
            ("class A {\nx", 1),
            ("class A\nA --> B", 2),
            ("class A\nA ..> A", 2),
            ("class A as B C", 1),
        ] {
            let error = read_plantuml(source).unwrap_err();
            assert!(
                matches!(&error, RenderError::InvalidPlantUml { line: l, .. } if *l == line),
                "{source}: {error}"
            );
        }
    }
}

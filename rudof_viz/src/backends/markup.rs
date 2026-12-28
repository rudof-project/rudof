//! Helpers for the PlantUML-style markup that some callers embed in labels: `[[url text]]`
//! hyperlinks, `<color:name>text</color>` and `<U+0041>` for a character.

/// A part of a text with the same color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Span {
    pub text: String,
    /// `None` is the color of the rest of the box.
    pub color: Option<String>,
}

/// A piece of a text with markup.
enum Piece<'a> {
    Text(&'a str),
    Char(char),
    Link { url: &'a str, label: &'a str },
    Color(Option<&'a str>),
}

/// Calls `f` with each piece of a text.
fn scan<'a>(s: &'a str, f: &mut dyn FnMut(Piece<'a>)) {
    let mut rest = s;
    while let Some(start) = rest.find(['[', '<']) {
        f(Piece::Text(&rest[..start]));
        rest = &rest[start..];
        let link = rest.strip_prefix("[[").and_then(|link| link.split_once("]]"));
        if let Some(((url, label), after)) = link.and_then(|(link, after)| Some((link.split_once(' ')?, after))) {
            f(Piece::Link { url, label });
            rest = after;
        } else if let Some((name, after)) = rest.strip_prefix("<color:").and_then(|tag| tag.split_once('>')) {
            f(Piece::Color(Some(name)));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("</color>") {
            f(Piece::Color(None));
            rest = after;
        } else if let Some((c, after)) = rest.strip_prefix("<U+").and_then(|code| code.split_once('>'))
            && let Some(c) = u32::from_str_radix(c, 16).ok().and_then(char::from_u32)
        {
            f(Piece::Char(c));
            rest = after;
        } else {
            f(Piece::Text(&rest[..1]));
            rest = &rest[1..];
        }
    }
    f(Piece::Text(rest));
}

/// Splits a text by color, without its links. The second value is the first URL: the backends
/// support only one link for each line.
pub(crate) fn spans(s: &str) -> (Vec<Span>, Option<String>) {
    let mut spans: Vec<Span> = Vec::new();
    let mut first_href = None;
    let mut color: Option<String> = None;
    let mut add = |text: &str, color: &Option<String>| match spans.last_mut() {
        Some(last) if last.color == *color => last.text.push_str(text),
        _ if text.is_empty() => {},
        _ => spans.push(Span {
            text: text.to_owned(),
            color: color.clone(),
        }),
    };
    scan(s, &mut |piece| match piece {
        Piece::Text(text) => add(text, &color),
        Piece::Char(c) => add(c.encode_utf8(&mut [0; 4]), &color),
        Piece::Link { url, label } => {
            if !url.is_empty() {
                first_href.get_or_insert_with(|| url.to_owned());
            }
            // The label can have other markup, but no other link
            scan(label, &mut |piece| match piece {
                Piece::Char(c) => add(c.encode_utf8(&mut [0; 4]), &color),
                Piece::Text(text) => add(text, &color),
                Piece::Link { .. } | Piece::Color(_) => {},
            });
        },
        Piece::Color(name) => color = name.map(str::to_owned),
    });
    (spans, first_href)
}

/// The text without its markup, with `<url>` for each link. In contrast with the label of a link,
/// it does not depend on the prefixes.
pub fn text_with_urls(s: &str) -> String {
    let mut text = String::new();
    scan(s, &mut |piece| match piece {
        Piece::Text(part) => text.push_str(part),
        Piece::Char(c) => text.push(c),
        Piece::Link { url, .. } => {
            text.push('<');
            text.push_str(url);
            text.push('>');
        },
        Piece::Color(_) => {},
    });
    text
}

/// The text without its markup, and its first URL.
pub(crate) fn strip_links(s: &str) -> (String, Option<String>) {
    let (spans, href) = spans(s);
    (spans.into_iter().map(|span| span.text).collect(), href)
}

/// The text of a title, a label or a compartment without its links and its colors.
pub fn plain_text(s: &str) -> String {
    strip_links(s).0
}

/// Escapes the characters of `text` that are markup, so that [`plain_text`] gives `text` again.
/// It also escapes the markup of PlantUML that rudof does not use, such as `//italic//`.
pub fn escape_markup(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut previous = None;
    for c in text.chars() {
        let is_pair = previous == Some(c) && "[]*/\"_-=.".contains(c);
        if is_pair || matches!(c, '<' | '~' | '\\') || c.is_control() {
            escaped.push_str(&format!("<U+{:04X}>", u32::from(c)));
            previous = None;
        } else {
            escaped.push(c);
            previous = Some(c);
        }
    }
    escaped
}

/// Writes `text` in a color.
pub fn colored(text: &str, color: crate::style::Color) -> String {
    format!("<color:{}>{text}</color>", color.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_a_single_link_and_captures_its_href() {
        let (text, href) = strip_links("[[http://example.org/x label]]");
        assert_eq!(text, "label");
        assert_eq!(href, Some("http://example.org/x".to_owned()));
    }

    #[test]
    fn strips_multiple_links_keeping_only_the_first_href() {
        let (text, href) = strip_links("[ [[http://example.org/a A]] [[http://example.org/b B]] ]");
        assert_eq!(text, "[ A B ]");
        assert_eq!(href, Some("http://example.org/a".to_owned()));
    }

    #[test]
    fn leaves_plain_text_untouched() {
        let (text, href) = strip_links("plain text");
        assert_eq!(text, "plain text");
        assert_eq!(href, None);
    }

    #[test]
    fn escaped_text_has_no_markup() {
        for text in [
            "[[a b]]",
            "[[[",
            "<color:red>",
            "<U+0041>",
            "http://a.b//c",
            "a\\nb~",
            "\"\"",
            "é<é",
        ] {
            let escaped = escape_markup(text);
            assert_eq!(plain_text(&escaped), text);
            assert!(!escaped.contains("[["), "{escaped}");
        }
        assert_eq!(plain_text("<U+zz> <U+0041> <U+0042"), "<U+zz> A <U+0042");
        assert_eq!(escape_markup("ex:p \"a\" . [ 1 ]"), "ex:p \"a\" . [ 1 ]");
    }

    #[test]
    fn a_link_can_be_its_url() {
        let text = "[[http://e.org/a my label]]~ <color:Red>OR</color> [ 1 ]";
        assert_eq!(text_with_urls(text), "<http://e.org/a>~ OR [ 1 ]");
    }

    #[test]
    fn colors_split_the_text() {
        let text = format!(
            "[[http://e.org/a A]] {} <b> [[c]]",
            colored("OR", crate::style::Color::Blue)
        );
        assert_eq!(plain_text(&text), "A OR <b> [[c]]");
        let spans: Vec<_> = spans(&text).0.into_iter().map(|s| (s.text, s.color)).collect();
        assert_eq!(
            spans,
            [
                ("A ".to_owned(), None),
                ("OR".to_owned(), Some("Blue".to_owned())),
                (" <b> [[c]]".to_owned(), None)
            ]
        );
    }
}

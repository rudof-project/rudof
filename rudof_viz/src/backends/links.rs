//! Helpers for the PlantUML-style `[[url text]]` hyperlinks that some callers embed in labels.

/// Parses out any PlantUML-style `[[url text]]` hyperlinks embedded in `s` (a convention some
/// `rudof_viz` callers still use for plain-`String` labels — see the module-level design note in
/// this crate's migration history), returning the plain display text with every such marker
/// replaced by its `text` portion, plus the first `url` found (Graphviz's HTML-like labels only
/// support links at the whole-cell granularity, so only one link per string can be honored).
pub(crate) fn strip_links(s: &str) -> (String, Option<String>) {
    let mut result = String::new();
    let mut first_href = None;
    let mut rest = s;
    while let Some(start) = rest.find("[[") {
        result.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        match after_open.find("]]") {
            Some(end) => {
                let inner = &after_open[..end];
                let (url, label) = inner.split_once(' ').unwrap_or(("", inner));
                if first_href.is_none() && !url.is_empty() {
                    first_href = Some(url.to_string());
                }
                result.push_str(label);
                rest = &after_open[end + 2..];
            },
            None => {
                result.push_str("[[");
                rest = after_open;
            },
        }
    }
    result.push_str(rest);
    (result, first_href)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_a_single_link_and_captures_its_href() {
        let (text, href) = strip_links("[[http://example.org/x label]]");
        assert_eq!(text, "label");
        assert_eq!(href, Some("http://example.org/x".to_string()));
    }

    #[test]
    fn strips_multiple_links_keeping_only_the_first_href() {
        let (text, href) = strip_links("[ [[http://example.org/a A]] [[http://example.org/b B]] ]");
        assert_eq!(text, "[ A B ]");
        assert_eq!(href, Some("http://example.org/a".to_string()));
    }

    #[test]
    fn leaves_plain_text_untouched() {
        let (text, href) = strip_links("plain text");
        assert_eq!(text, "plain text");
        assert_eq!(href, None);
    }
}

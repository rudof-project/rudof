//! The HTML content algorithms of JSON-LD 1.1
//! (<https://www.w3.org/TR/json-ld11-api/#html-content-algorithms>).

use rudof_iri::IriS;
use scraper::{ElementRef, Html};
use serde_json::Value;

use crate::{ExtractedJsonLd, JsonLdError};

/// The steps of "Process HTML" that select the script elements and read their content.
pub(crate) fn extract(
    html: &str,
    base: &IriS,
    fragment: Option<&str>,
    extract_all_scripts: bool,
) -> Result<ExtractedJsonLd, JsonLdError> {
    let document = Html::parse_document(html);
    let base = document_base(&document, base);
    let elements: Vec<ElementRef<'_>> = document
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .collect();

    let source = if let Some(fragment) = fragment {
        // The fragment selects the element with that id, after percent-decoding.
        let id = percent_decode(fragment);
        let element = elements
            .iter()
            .find(|e| e.attr("id") == Some(id.as_str()))
            .ok_or_else(|| JsonLdError::LoadingDocumentFailed(format!("no element has the id '{id}'")))?;
        if !is_json_ld_script(element) {
            return Err(JsonLdError::LoadingDocumentFailed(format!(
                "the element with the id '{id}' is not a JSON-LD script element"
            )));
        }
        Some(text_content(element))
    } else if !extract_all_scripts {
        let element = elements.iter().find(|e| is_json_ld_script(e)).ok_or_else(|| {
            JsonLdError::LoadingDocumentFailed("the document has no JSON-LD script element".to_string())
        })?;
        Some(text_content(element))
    } else {
        None
    };

    let document = match source {
        Some(source) => script_content(&source)?,
        None => {
            // extractAllScripts: the content of every script, with arrays merged.
            let mut all = Vec::new();
            for element in elements.iter().filter(|e| is_json_ld_script(e)) {
                match script_content(&text_content(element))? {
                    Value::Array(items) => all.extend(items),
                    item => all.push(item),
                }
            }
            Value::Array(all)
        },
    };
    Ok(ExtractedJsonLd { document, base })
}

/// The Extract Script Content algorithm: the content must be a valid JSON document.
fn script_content(source: &str) -> Result<Value, JsonLdError> {
    serde_json::from_str(source).map_err(|e| JsonLdError::InvalidScriptElement(e.to_string()))
}

/// A script element with the type `application/ld+json`. The type can have parameters.
fn is_json_ld_script(element: &ElementRef<'_>) -> bool {
    element.value().name() == "script"
        && element.attr("type").is_some_and(|t| {
            t.split(';')
                .next()
                .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/ld+json"))
        })
}

fn text_content(element: &ElementRef<'_>) -> String {
    element.text().collect()
}

/// The document base URL of HTML: the first `<base href>`, resolved against `base`.
fn document_base(document: &Html, base: &IriS) -> IriS {
    document
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "base" && e.attr("href").is_some())
        .and_then(|e| base.resolve_str(e.attr("href")?.trim()).ok())
        .unwrap_or_else(|| base.clone())
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                i += 3;
            },
            (byte, _) => {
                decoded.push(byte);
                i += 1;
            },
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments_are_percent_decoded() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("100%"), "100%");
    }
}

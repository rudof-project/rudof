use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, OrderManifest};
use crate::runner::one_line;
use oxrdf::Term;
use shacl::ui::UiItem;

/// Runs a `sht:EvalOrder` test. The result is the reason of the failure.
pub(super) fn run(entry: &ManifestTestEntry) -> Result<Option<String>, TestSuiteError> {
    let mut manifest = OrderManifest::new(&entry.path)?;
    let test = manifest.test_at(entry.index)?;
    let expected = show(&test.expected);

    Ok(match manifest.evaluate(&test) {
        Ok(actual) => (actual != test.expected).then(|| {
            format!(
                "the order is not the expected one\nExpected: {expected}\nActual:   {}",
                show(&actual)
            )
        }),
        Err(e) => Some(format!(
            "expected an order, got a failure: {}\nExpected: {expected}",
            one_line(e)
        )),
    })
}

/// The items, as a Turtle list. A group has its members after it
fn show(items: &[UiItem<Term>]) -> String {
    let items: String = items
        .iter()
        .map(|item| match item {
            UiItem::Property(property) => format!("{property} "),
            UiItem::Group { group, members } => format!("{group} {} ", show(members)),
        })
        .collect();
    format!("( {items})")
}

use crate::TestSuiteError;
use crate::manifest::{ManifestTestEntry, NodeExprManifest};
use crate::runner::one_line;
use oxrdf::vocab::xsd;
use oxrdf::{Literal, Term};
use oxsdatatypes::Decimal;
use std::str::FromStr;

/// Runs a `sht:EvalNodeExpr` test. The result is the reason of the failure.
pub(super) fn run(entry: &ManifestTestEntry) -> Result<Option<String>, TestSuiteError> {
    let mut manifest = NodeExprManifest::new(&entry.path)?;
    let test = manifest.test_at(entry.index)?;

    let (actual, expected) = match (manifest.evaluate(&test)?, &test.expected) {
        (Ok(actual), Some(expected)) => (actual, expected),
        (Err(_), None) => return Ok(None),
        (Ok(actual), None) => {
            return Ok(Some(format!(
                "expected a failure, got output nodes\nActual:   {}",
                show(&actual)
            )));
        },
        (Err(e), Some(expected)) => {
            return Ok(Some(format!(
                "expected output nodes, got a failure: {}\nExpected: {}",
                one_line(e),
                show(expected)
            )));
        },
    };

    let equals = same_nodes(&actual, expected, test.ignore_order);

    Ok((!equals).then(|| {
        format!(
            "the output nodes are not the expected ones\nExpected: {}\nActual:   {}",
            show(expected),
            show(&actual)
        )
    }))
}

fn same_nodes(actual: &[Term], expected: &[Term], ignore_order: bool) -> bool {
    let nodes = |terms: &[Term]| {
        let mut nodes: Vec<_> = terms.iter().map(canonical).collect();
        if ignore_order {
            nodes.sort();
        }
        nodes
    };
    nodes(actual) == nodes(expected)
}

/// The text of a term. The suite writes decimals as `4.0` and `"00"`, and SPARQL only defines their
/// value, so all the forms of a decimal have the same text.
fn canonical(term: &Term) -> String {
    match term {
        Term::Literal(literal) if literal.datatype() == xsd::DECIMAL => match Decimal::from_str(literal.value()) {
            Ok(decimal) => Literal::from(decimal).to_string(),
            Err(_) => term.to_string(),
        },
        _ => term.to_string(),
    }
}

/// The terms, as a Turtle list
fn show(terms: &[Term]) -> String {
    let terms: String = terms.iter().map(|t| format!("{t} ")).collect();
    format!("( {terms})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(value: &str, datatype: oxrdf::NamedNodeRef<'_>) -> Term {
        Literal::new_typed_literal(value, datatype).into()
    }

    fn decimal(value: &str) -> Term {
        term(value, xsd::DECIMAL)
    }

    #[test]
    fn decimals_are_compared_by_value() {
        // SPARQL does not define which form of a decimal a function returns
        assert!(same_nodes(&[decimal("4")], &[decimal("4.0")], false));
        assert!(same_nodes(&[decimal("0")], &[decimal("00")], false));
        assert!(!same_nodes(&[decimal("4")], &[decimal("4.1")], false));
        assert!(!same_nodes(&[term("4", xsd::INTEGER)], &[decimal("4.0")], false));
        assert!(!same_nodes(
            &[term("4", xsd::STRING)],
            &[term("4.0", xsd::STRING)],
            false
        ));
    }

    #[test]
    fn the_order_counts_unless_the_test_ignores_it() {
        let (one, two) = (decimal("1"), decimal("2"));
        let (actual, expected) = ([one.clone(), two.clone()], [two, one]);
        assert!(!same_nodes(&actual, &expected, false));
        assert!(same_nodes(&actual, &expected, true));
        assert!(!same_nodes(&actual, &expected[..1], true));
    }
}

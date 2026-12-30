use crate::display::Color;
use colored::{ColoredString, Colorize};
use prefixmap::PrefixMap;
use rudof_rdf::rdf_core::term::Object;
use shacl::types::Severity;
use shacl::validator::report::{ValidationReport, ValidationReportSorting, ValidationResult};
use std::cmp::Ordering;
use std::io::{Error, Write};
use tabled::builder::Builder;
use tabled::settings::object::Segment;
use tabled::settings::{Modify, Style, Width};

// Maybe this could be implemented as a builder?
pub trait Table {
    fn table<W: Write>(
        &self,
        writer: W,
        sort_by: Option<ValidationReportSorting>,
        detailed: Option<bool>,
        colored: Option<bool>,
        termial_width: Option<usize>,
    ) -> Result<(), Error>;
}

impl Table for ValidationReport {
    fn table<W: Write>(
        &self,
        mut writer: W,
        sort_by: Option<ValidationReportSorting>,
        detailed: Option<bool>,
        colored: Option<bool>,
        terminal_width: Option<usize>,
    ) -> Result<(), Error> {
        if self.results().is_empty() && self.evidences().is_empty() {
            return if self.conforms() {
                write!(writer, "No Errors found")
            } else {
                // `store_errors = false`: the data doesn't conform, but no
                // per-violation detail was kept to show in a table.
                write!(
                    writer,
                    "Does not conform (violation details were not retained; set store_errors = true to see them)"
                )
            };
        }

        let detailed = detailed.unwrap_or(false);
        let terminal_width = terminal_width.unwrap_or(80);
        let colored = colored.unwrap_or(false);

        let mut builder = Builder::default();
        let mut header = vec!["Severity", "Node", "Component", "Path", "Value", "Source shape"];
        if detailed {
            header.push("Details");
        }
        builder.push_record(header);

        let pm = if colored {
            PrefixMap::basic().with_hyperlink(true).with_default_colors()
        } else {
            PrefixMap::basic()
        };

        let mut rows = Vec::new();
        for result in self.results() {
            let severity_str = pm.qualify(&result.severity().into());
            let severity = match colored {
                true => severity_str.color(result.severity().color()),
                false => ColoredString::from(severity_str),
            }
            .to_string();
            let node = self.nodes_prefixmap().show(result.focus_node());
            let component = self.nodes_prefixmap().show(result.constraint_component());
            let path = self.nodes_prefixmap().show(&result.path());
            let source = self.nodes_prefixmap().show(&result.source());
            let value = self.nodes_prefixmap().show(&result.value());

            let mut record = vec![severity, node, component, path, value, source];

            // The messages are in a hash map
            let mut messages: Vec<_> = result.message().iter().collect();
            messages.sort();
            let mut details = messages.into_iter().fold(String::new(), |acc, (lang, msg)| match lang {
                None => format!("{acc}- {msg}\n"),
                Some(lang) => format!("{acc}- {lang}: {msg}\n"),
            });
            if !result.details().is_empty() {
                details.push_str("Caused by (sh:detail):\n");
                write_nested_results(&mut details, result.details(), self.nodes_prefixmap(), 1);
            }
            if detailed {
                record.push(details.clone());
            }
            rows.push(Row {
                severity: severity_rank(result.severity()),
                node: result.focus_node(),
                component: result.constraint_component(),
                path: result.path().map(ToString::to_string),
                value: result.value(),
                source: result.source(),
                details,
                record,
            });
        }

        // Nodes/shapes that conform, shown alongside the violations so a
        // report with `store_evidences` enabled tells the full story in one
        // table — marked "Conforms" in green rather than a real severity,
        // since evidence isn't a violation.
        for evidence in self.evidences() {
            let status_str = "Conforms";
            let status = match colored {
                true => status_str.green(),
                false => ColoredString::from(status_str),
            }
            .to_string();
            let node = self.nodes_prefixmap().show(evidence.focus_node());
            let component = self.nodes_prefixmap().show(evidence.constraint_component());
            let path = self.nodes_prefixmap().show(&evidence.path());
            let source = self.nodes_prefixmap().show(&evidence.source());
            let value = self.nodes_prefixmap().show(&evidence.value());

            let mut record = vec![status, node, component.clone(), path, value, source];

            let details = format!("- {component} satisfied\n");
            if detailed {
                record.push(match colored {
                    true => details.green().to_string(),
                    false => details.clone(),
                });
            }
            rows.push(Row {
                severity: CONFORMS_RANK,
                node: evidence.focus_node(),
                component: evidence.constraint_component(),
                path: evidence.path().map(ToString::to_string),
                value: evidence.value(),
                source: evidence.source(),
                details,
                record,
            });
        }

        let sort_by = sort_by.unwrap_or(ValidationReportSorting::Severity);
        rows.sort_by(|a, b| a.compare(b, sort_by));
        for row in rows {
            builder.push_record(row.record);
        }

        let table = builder
            .build()
            .with(Style::modern_rounded())
            .with(Modify::new(Segment::all()).with(Width::wrap(terminal_width)))
            .to_string();
        write!(writer, "{table}")
    }
}

/// A row of the table, with what sorts it.
struct Row<'a> {
    severity: u8,
    node: &'a Object,
    component: &'a Object,
    path: Option<String>,
    value: Option<&'a Object>,
    source: Option<&'a Object>,
    details: String,
    record: Vec<String>,
}

/// The rows of the evidences go after the results.
const CONFORMS_RANK: u8 = u8::MAX;

/// The most severe one is the first one. A severity of the user goes after those of SHACL.
fn severity_rank(severity: &Severity) -> u8 {
    match severity {
        Severity::Violation => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
        Severity::Debug => 3,
        Severity::Trace => 4,
        Severity::Generic(_) => 5,
    }
}

impl Row<'_> {
    /// The order of `sort_by`. The other columns decide between equal values, so the order of the
    /// rows does not change between runs.
    fn compare(&self, other: &Self, sort_by: ValidationReportSorting) -> Ordering {
        let by = |sorting| match sorting {
            ValidationReportSorting::Severity => self.severity.cmp(&other.severity),
            ValidationReportSorting::Node => compare_terms(Some(self.node), Some(other.node)),
            ValidationReportSorting::Component => compare_terms(Some(self.component), Some(other.component)),
            ValidationReportSorting::Path => self.path.cmp(&other.path),
            ValidationReportSorting::Value => compare_terms(self.value, other.value),
            ValidationReportSorting::Shape | ValidationReportSorting::Source => {
                compare_terms(self.source, other.source)
            },
            ValidationReportSorting::Details => self.details.cmp(&other.details),
        };
        by(sort_by)
            .then_with(|| by(ValidationReportSorting::Severity))
            .then_with(|| by(ValidationReportSorting::Node))
            .then_with(|| by(ValidationReportSorting::Path))
            .then_with(|| by(ValidationReportSorting::Component))
            .then_with(|| by(ValidationReportSorting::Value))
            .then_with(|| by(ValidationReportSorting::Source))
            .then_with(|| by(ValidationReportSorting::Details))
            .then_with(|| self.record.cmp(&other.record))
    }
}

/// Numbers go before other terms, and their value sorts them. The order of `Object` cannot compare
/// all the literals.
fn compare_terms(a: Option<&Object>, b: Option<&Object>) -> Ordering {
    let number = |term: Option<&Object>| match term {
        Some(Object::Literal(literal)) => literal.numeric_value()?.to_decimal(),
        _ => None,
    };
    let text = |term: Option<&Object>| term.map(ToString::to_string);
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then_with(|| text(a).cmp(&text(b)))
}

/// Appends one line per nested (`sh:detail`) result, indented by `depth`,
/// followed by that result's own nested results.
fn write_nested_results(out: &mut String, results: &[ValidationResult], pm: &PrefixMap, depth: usize) {
    let indent = "  ".repeat(depth);
    for result in results {
        out.push_str(&format!(
            "{indent}- {} {}",
            pm.show(result.focus_node()),
            pm.show(result.constraint_component())
        ));
        if let Some(path) = result.path() {
            out.push_str(&format!(" path: {}", pm.show(&Some(path))));
        }
        if let Some(value) = result.value() {
            out.push_str(&format!(" value: {}", pm.show(value)));
        }
        if let Some(source) = result.source() {
            out.push_str(&format!(" shape: {}", pm.show(source)));
        }
        out.push('\n');
        write_nested_results(out, result.details(), pm, depth + 1);
    }
}

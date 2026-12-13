use crate::compact::{ParseError, Span};
use nom::error::ErrorKind;
use std::fmt::Debug;
use thiserror::Error;

/// A [`ParseError`] at a location of the input.
#[derive(Debug, Error)]
#[error("Parse error on line {}, column {}: {}\nat {}{}",
  .line, .column,
  .source,
  .fragment,
  format_parse_error_context(.context))]
pub struct LocatedParseError {
    #[source]
    pub source: Box<ParseError>,
    pub line: u32,
    pub column: usize,
    pub fragment: String,
    pub context: Vec<LocatedParseError>,
}

impl LocatedParseError {
    /// Appends another [`LocatedParseError`] as context to this error.
    pub(crate) fn append(&mut self, other: LocatedParseError) {
        self.context.push(other)
    }
}

pub(crate) fn format_parse_error_context(context: &[LocatedParseError]) -> String {
    let mut fragments = Vec::new();
    for error in context {
        let error_string = format!("{error}");
        for line in error_string.split('\n') {
            fragments.push(format!("  {line}"));
        }
    }
    if fragments.is_empty() {
        String::new()
    } else {
        format!("\nContext:\n{}", fragments.join("\n"))
    }
}

impl nom::error::ParseError<Span<'_>> for LocatedParseError {
    fn from_error_kind(input: Span<'_>, kind: ErrorKind) -> Self {
        ParseError::SyntaxError(kind.description().to_owned()).at(input)
    }

    fn append(_input: Span<'_>, _kind: ErrorKind, other: Self) -> Self {
        other
    }
}

impl ParseError {
    /// Locates this error at the start of `input`.
    pub(crate) fn at(self, input: Span<'_>) -> LocatedParseError {
        let fragment: String = input.fragment().chars().take(60).collect();
        LocatedParseError {
            source: Box::new(self),
            line: input.location_line(),
            column: input.get_utf8_column(),
            fragment: fragment.split('\n').next().unwrap_or_default().to_owned(),
            context: Vec::new(),
        }
    }
}

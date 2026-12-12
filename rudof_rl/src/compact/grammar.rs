//! Generic combinators of the grammar: white space, comments, tokens and keywords.

use crate::compact::{IRes, LocatedParseError, ParseError, Span};
use nom::{
    Err, Parser,
    branch::alt,
    bytes::complete::{is_not, tag, tag_no_case},
    character::complete::{multispace1, satisfy},
    combinator::{not, value},
    multi::many0,
    sequence::{pair, preceded, terminated},
};

/// A combinator that replaces the error of `parser` with `error`, keeping the
/// original error as context.
pub(crate) fn map_error<'a, T: 'a>(
    mut parser: impl Parser<Span<'a>, Output = T, Error = LocatedParseError> + 'a,
    mut error: impl FnMut() -> ParseError + 'a,
) -> impl FnMut(Span<'a>) -> IRes<'a, T> + 'a {
    move |input| {
        parser.parse(input).map_err(|e| match e {
            Err::Incomplete(_) => e,
            Err::Error(context) => {
                let mut err = error().at(input);
                err.append(context);
                Err::Error(err)
            },
            Err::Failure(context) => {
                let mut err = error().at(input);
                err.append(context);
                Err::Failure(err)
            },
        })
    }
}

/// A comment: from `#` to the end of the line.
fn comment(input: Span<'_>) -> IRes<'_, ()> {
    alt((value((), pair(tag("#"), is_not("\n\r"))), value((), tag("#")))).parse(input)
}

/// White space and comments, possibly none.
pub(crate) fn tws0(input: Span<'_>) -> IRes<'_, ()> {
    value((), many0(alt((value((), multispace1), comment)))).parse(input)
}

/// A token, after white space and comments.
pub(crate) fn token<'a>(token: &'static str) -> impl FnMut(Span<'a>) -> IRes<'a, Span<'a>> {
    map_error(preceded(tws0, tag(token)), move || {
        ParseError::Expected(format!("'{token}'"))
    })
}

/// A case-insensitive keyword that is a complete word, after white space and
/// comments: `NOT` does not match the start of `not:x` or of `NOTE`.
pub(crate) fn keyword<'a>(kw: &'static str) -> impl FnMut(Span<'a>) -> IRes<'a, Span<'a>> {
    map_error(
        preceded(tws0, terminated(tag_no_case(kw), not(satisfy(is_name_char)))),
        move || ParseError::Expected(kw.to_owned()),
    )
}

/// A character that can continue a keyword into a name or a prefixed name.
pub(crate) fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')
}

/// Turns a recoverable error into a failure, so that `alt` and `opt` do not
/// try other branches after a construct has clearly started.
pub(crate) fn cut_err<T>(r: IRes<'_, T>) -> IRes<'_, T> {
    r.map_err(|e| match e {
        Err::Error(e) => Err::Failure(e),
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_are_whole_words() {
        assert!(keyword("NOT")(Span::new(" not {")).is_ok());
        assert!(keyword("NOT")(Span::new("not:x")).is_err());
        assert!(keyword("NOT")(Span::new("NOTE")).is_err());
    }

    #[test]
    fn comments_are_white_space() {
        let (rest, ()) = tws0(Span::new("  # a comment\n  RULE")).unwrap();
        assert_eq!(*rest.fragment(), "RULE");
    }
}

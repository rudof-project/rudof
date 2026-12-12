use crate::term::Term;
use std::collections::BTreeSet;
use std::fmt;

/// A SPARQL expression, as used in `FILTER` and `SET`.
///
/// The type of variables is a parameter: the AST uses variable names and the
/// IR uses the slots of a solution.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Expression<V> {
    Var(V),
    Constant(Term),
    Or(Box<Expression<V>>, Box<Expression<V>>),
    And(Box<Expression<V>>, Box<Expression<V>>),
    Equal(Box<Expression<V>>, Box<Expression<V>>),
    NotEqual(Box<Expression<V>>, Box<Expression<V>>),
    Less(Box<Expression<V>>, Box<Expression<V>>),
    Greater(Box<Expression<V>>, Box<Expression<V>>),
    LessOrEqual(Box<Expression<V>>, Box<Expression<V>>),
    GreaterOrEqual(Box<Expression<V>>, Box<Expression<V>>),
    In(Box<Expression<V>>, Vec<Expression<V>>),
    NotIn(Box<Expression<V>>, Vec<Expression<V>>),
    Add(Box<Expression<V>>, Box<Expression<V>>),
    Subtract(Box<Expression<V>>, Box<Expression<V>>),
    Multiply(Box<Expression<V>>, Box<Expression<V>>),
    Divide(Box<Expression<V>>, Box<Expression<V>>),
    UnaryPlus(Box<Expression<V>>),
    UnaryMinus(Box<Expression<V>>),
    Not(Box<Expression<V>>),
    /// `<<( s p o )>>` in an expression.
    Triple(Box<Expression<V>>, Box<Expression<V>>, Box<Expression<V>>),
    Call(Function, Vec<Expression<V>>),
}

impl<V> Expression<V> {
    /// Rewrites the variables of the expression.
    pub fn try_map_vars<W, E>(&self, f: &mut dyn FnMut(&V) -> Result<W, E>) -> Result<Expression<W>, E> {
        use Expression::*;
        let mut boxed = |e: &Expression<V>| e.try_map_vars(f).map(Box::new);
        Ok(match self {
            Var(v) => Var(f(v)?),
            Constant(t) => Constant(t.clone()),
            Or(x, y) => Or(boxed(x)?, boxed(y)?),
            And(x, y) => And(boxed(x)?, boxed(y)?),
            Equal(x, y) => Equal(boxed(x)?, boxed(y)?),
            NotEqual(x, y) => NotEqual(boxed(x)?, boxed(y)?),
            Less(x, y) => Less(boxed(x)?, boxed(y)?),
            Greater(x, y) => Greater(boxed(x)?, boxed(y)?),
            LessOrEqual(x, y) => LessOrEqual(boxed(x)?, boxed(y)?),
            GreaterOrEqual(x, y) => GreaterOrEqual(boxed(x)?, boxed(y)?),
            Add(x, y) => Add(boxed(x)?, boxed(y)?),
            Subtract(x, y) => Subtract(boxed(x)?, boxed(y)?),
            Multiply(x, y) => Multiply(boxed(x)?, boxed(y)?),
            Divide(x, y) => Divide(boxed(x)?, boxed(y)?),
            In(x, list) => In(
                boxed(x)?,
                list.iter().map(|e| boxed(e).map(|e| *e)).collect::<Result<_, _>>()?,
            ),
            NotIn(x, list) => NotIn(
                boxed(x)?,
                list.iter().map(|e| boxed(e).map(|e| *e)).collect::<Result<_, _>>()?,
            ),
            UnaryPlus(x) => UnaryPlus(boxed(x)?),
            UnaryMinus(x) => UnaryMinus(boxed(x)?),
            Not(x) => Not(boxed(x)?),
            Triple(x, y, z) => Triple(boxed(x)?, boxed(y)?, boxed(z)?),
            Call(func, args) => Call(
                func.clone(),
                args.iter().map(|e| boxed(e).map(|e| *e)).collect::<Result<_, _>>()?,
            ),
        })
    }

    /// Calls `f` on each variable of the expression.
    pub fn for_each_var(&self, f: &mut impl FnMut(&V)) {
        use Expression::*;
        match self {
            Var(v) => f(v),
            Constant(_) => {},
            Or(a, b)
            | And(a, b)
            | Equal(a, b)
            | NotEqual(a, b)
            | Less(a, b)
            | Greater(a, b)
            | LessOrEqual(a, b)
            | GreaterOrEqual(a, b)
            | Add(a, b)
            | Subtract(a, b)
            | Multiply(a, b)
            | Divide(a, b) => {
                a.for_each_var(f);
                b.for_each_var(f);
            },
            In(a, list) | NotIn(a, list) => {
                a.for_each_var(f);
                list.iter().for_each(|e| e.for_each_var(f));
            },
            UnaryPlus(a) | UnaryMinus(a) | Not(a) => a.for_each_var(f),
            Triple(s, p, o) => {
                s.for_each_var(f);
                p.for_each_var(f);
                o.for_each_var(f);
            },
            Call(_, args) => args.iter().for_each(|e| e.for_each_var(f)),
        }
    }
}

impl<V: Ord + Clone> Expression<V> {
    pub fn vars(&self) -> BTreeSet<V> {
        let mut vars = BTreeSet::new();
        self.for_each_var(&mut |v| {
            vars.insert(v.clone());
        });
        vars
    }
}

/// The function of a function call.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Function {
    Builtin(BuiltinFunction),
    /// A function call `iri(args)`, for example a cast like `xsd:integer(?x)`.
    Iri(String),
}

/// The SPARQL builtin functions that SPARQL-RL has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinFunction {
    Str,
    Lang,
    LangMatches,
    LangDir,
    Datatype,
    Iri,
    Bnode,
    Abs,
    Ceil,
    Floor,
    Round,
    Concat,
    SubStr,
    StrLen,
    Replace,
    UCase,
    LCase,
    EncodeForUri,
    Contains,
    StrStarts,
    StrEnds,
    StrBefore,
    StrAfter,
    Year,
    Month,
    Day,
    Hours,
    Minutes,
    Seconds,
    Timezone,
    Tz,
    Now,
    Uuid,
    StrUuid,
    If,
    StrLang,
    StrLangDir,
    StrDt,
    SameTerm,
    IsIri,
    IsBlank,
    IsLiteral,
    IsNumeric,
    HasLang,
    HasLangDir,
    Regex,
    IsTriple,
    Triple,
    Subject,
    Predicate,
    Object,
}

impl BuiltinFunction {
    /// The function for a keyword, case-insensitive, with the number of
    /// arguments it takes: `(min, max)`, where `None` is no limit.
    pub fn from_keyword(name: &str) -> Option<(Self, usize, Option<usize>)> {
        use BuiltinFunction::*;
        let r = match name.to_ascii_uppercase().as_str() {
            "STR" => (Str, 1, Some(1)),
            "LANG" => (Lang, 1, Some(1)),
            "LANGMATCHES" => (LangMatches, 2, Some(2)),
            "LANGDIR" => (LangDir, 1, Some(1)),
            "DATATYPE" => (Datatype, 1, Some(1)),
            "IRI" | "URI" => (Iri, 1, Some(1)),
            "BNODE" => (Bnode, 0, Some(1)),
            "ABS" => (Abs, 1, Some(1)),
            "CEIL" => (Ceil, 1, Some(1)),
            "FLOOR" => (Floor, 1, Some(1)),
            "ROUND" => (Round, 1, Some(1)),
            "CONCAT" => (Concat, 0, None),
            "SUBSTR" => (SubStr, 2, Some(3)),
            "STRLEN" => (StrLen, 1, Some(1)),
            "REPLACE" => (Replace, 3, Some(4)),
            "UCASE" => (UCase, 1, Some(1)),
            "LCASE" => (LCase, 1, Some(1)),
            "ENCODE_FOR_URI" => (EncodeForUri, 1, Some(1)),
            "CONTAINS" => (Contains, 2, Some(2)),
            "STRSTARTS" => (StrStarts, 2, Some(2)),
            "STRENDS" => (StrEnds, 2, Some(2)),
            "STRBEFORE" => (StrBefore, 2, Some(2)),
            "STRAFTER" => (StrAfter, 2, Some(2)),
            "YEAR" => (Year, 1, Some(1)),
            "MONTH" => (Month, 1, Some(1)),
            "DAY" => (Day, 1, Some(1)),
            "HOURS" => (Hours, 1, Some(1)),
            "MINUTES" => (Minutes, 1, Some(1)),
            "SECONDS" => (Seconds, 1, Some(1)),
            "TIMEZONE" => (Timezone, 1, Some(1)),
            "TZ" => (Tz, 1, Some(1)),
            "NOW" => (Now, 0, Some(0)),
            "UUID" => (Uuid, 0, Some(0)),
            "STRUUID" => (StrUuid, 0, Some(0)),
            "IF" => (If, 3, Some(3)),
            "STRLANG" => (StrLang, 2, Some(2)),
            "STRLANGDIR" => (StrLangDir, 3, Some(3)),
            "STRDT" => (StrDt, 2, Some(2)),
            "SAMETERM" => (SameTerm, 2, Some(2)),
            "ISIRI" | "ISURI" => (IsIri, 1, Some(1)),
            "ISBLANK" => (IsBlank, 1, Some(1)),
            "ISLITERAL" => (IsLiteral, 1, Some(1)),
            "ISNUMERIC" => (IsNumeric, 1, Some(1)),
            "HASLANG" => (HasLang, 1, Some(1)),
            "HASLANGDIR" => (HasLangDir, 1, Some(1)),
            "REGEX" => (Regex, 2, Some(3)),
            "ISTRIPLE" => (IsTriple, 1, Some(1)),
            "TRIPLE" => (Triple, 3, Some(3)),
            "SUBJECT" => (Subject, 1, Some(1)),
            "PREDICATE" => (Predicate, 1, Some(1)),
            "OBJECT" => (Object, 1, Some(1)),
            _ => return None,
        };
        Some(r)
    }
}

impl fmt::Display for BuiltinFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", format!("{self:?}").to_ascii_uppercase())
    }
}

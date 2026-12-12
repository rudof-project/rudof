//! Evaluation of SPARQL expressions over a solution.
//!
//! An error is `Err(())`: SPARQL-RL drops the solution, or the group, where
//! an error happens, so there is nothing more to say about it.

use crate::ast::{BuiltinFunction, Expression, Function};
use crate::engine::context::EvalContext;
use crate::ir::Slot;
use crate::term::{Direction, Literal, Term, Triple};
use crate::vocab::*;
use regex::Regex;
use rust_decimal::Decimal;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use std::cmp::Ordering;
use std::str::FromStr;

pub(crate) type Value = Result<Term, ()>;

const XSD_INTEGER_TYPES: [&str; 13] = [
    XSD_INTEGER,
    "http://www.w3.org/2001/XMLSchema#int",
    "http://www.w3.org/2001/XMLSchema#long",
    "http://www.w3.org/2001/XMLSchema#short",
    "http://www.w3.org/2001/XMLSchema#byte",
    "http://www.w3.org/2001/XMLSchema#nonNegativeInteger",
    "http://www.w3.org/2001/XMLSchema#nonPositiveInteger",
    "http://www.w3.org/2001/XMLSchema#positiveInteger",
    "http://www.w3.org/2001/XMLSchema#negativeInteger",
    "http://www.w3.org/2001/XMLSchema#unsignedLong",
    "http://www.w3.org/2001/XMLSchema#unsignedInt",
    "http://www.w3.org/2001/XMLSchema#unsignedShort",
    "http://www.w3.org/2001/XMLSchema#unsignedByte",
];

/// A numeric value, with the SPARQL type promotion order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Num {
    Integer(i128),
    Decimal(Decimal),
    Float(f32),
    Double(f64),
}

impl Num {
    pub fn from_literal(l: &Literal) -> Option<Num> {
        let lex = l.lexical_form().trim();
        let dt = l.datatype();
        if XSD_INTEGER_TYPES.contains(&dt) {
            lex.strip_prefix('+').unwrap_or(lex).parse().ok().map(Num::Integer)
        } else if dt == XSD_DECIMAL {
            if lex.contains(['e', 'E']) {
                return None;
            }
            Decimal::from_str(lex).ok().map(Num::Decimal)
        } else if dt == XSD_DOUBLE {
            parse_float(lex).map(Num::Double)
        } else if dt == XSD_FLOAT {
            parse_float(lex).map(|f| Num::Float(f as f32))
        } else {
            None
        }
    }

    fn rank(self) -> u8 {
        match self {
            Num::Integer(_) => 0,
            Num::Decimal(_) => 1,
            Num::Float(_) => 2,
            Num::Double(_) => 3,
        }
    }

    fn to_decimal(self) -> Option<Decimal> {
        match self {
            Num::Integer(i) => Decimal::from_i128(i),
            Num::Decimal(d) => Some(d),
            Num::Float(f) => Decimal::from_f32(f),
            Num::Double(d) => Decimal::from_f64(d),
        }
    }

    fn to_f64(self) -> f64 {
        match self {
            Num::Integer(i) => i as f64,
            Num::Decimal(d) => d.to_f64().unwrap_or(f64::NAN),
            Num::Float(f) => f64::from(f),
            Num::Double(d) => d,
        }
    }

    /// Both numbers promoted to their common type.
    fn promote(a: Num, b: Num) -> Option<(Num, Num)> {
        let rank = a.rank().max(b.rank());
        let to = |n: Num| -> Option<Num> {
            Some(match rank {
                0 => n,
                1 => Num::Decimal(n.to_decimal()?),
                2 => Num::Float(n.to_f64() as f32),
                _ => Num::Double(n.to_f64()),
            })
        };
        Some((to(a)?, to(b)?))
    }

    pub fn to_term(self) -> Term {
        let (lex, dt) = match self {
            Num::Integer(i) => (i.to_string(), XSD_INTEGER),
            Num::Decimal(d) => (canonical_decimal(d), XSD_DECIMAL),
            Num::Float(f) => (canonical_double(f64::from(f)), XSD_FLOAT),
            Num::Double(d) => (canonical_double(d), XSD_DOUBLE),
        };
        Term::Literal(Literal::typed(lex, dt))
    }

    pub fn compare(a: Num, b: Num) -> Option<Ordering> {
        match Num::promote(a, b)? {
            (Num::Integer(x), Num::Integer(y)) => Some(x.cmp(&y)),
            (Num::Decimal(x), Num::Decimal(y)) => Some(x.cmp(&y)),
            (x, y) => x.to_f64().partial_cmp(&y.to_f64()),
        }
    }

    pub fn add(a: Num, b: Num) -> Option<Num> {
        Num::arith(a, b, i128::checked_add, Decimal::checked_add, |x, y| x + y)
    }

    fn subtract(a: Num, b: Num) -> Option<Num> {
        Num::arith(a, b, i128::checked_sub, Decimal::checked_sub, |x, y| x - y)
    }

    fn multiply(a: Num, b: Num) -> Option<Num> {
        Num::arith(a, b, i128::checked_mul, Decimal::checked_mul, |x, y| x * y)
    }

    fn divide(a: Num, b: Num) -> Option<Num> {
        // Integer division gives a decimal.
        let (a, b) = match (a, b) {
            (Num::Integer(x), Num::Integer(y)) => (
                Num::Decimal(Decimal::from_i128(x)?),
                Num::Decimal(Decimal::from_i128(y)?),
            ),
            other => other,
        };
        Num::arith(a, b, |_, _| None, Decimal::checked_div, |x, y| x / y)
    }

    fn arith(
        a: Num,
        b: Num,
        int: fn(i128, i128) -> Option<i128>,
        dec: fn(Decimal, Decimal) -> Option<Decimal>,
        float: fn(f64, f64) -> f64,
    ) -> Option<Num> {
        match Num::promote(a, b)? {
            (Num::Integer(x), Num::Integer(y)) => int(x, y).map(Num::Integer),
            (Num::Decimal(x), Num::Decimal(y)) => dec(x, y).map(Num::Decimal),
            (Num::Float(x), Num::Float(y)) => Some(Num::Float(float(f64::from(x), f64::from(y)) as f32)),
            (x, y) => Some(Num::Double(float(x.to_f64(), y.to_f64()))),
        }
    }

    fn negate(self) -> Num {
        match self {
            Num::Integer(i) => Num::Integer(-i),
            Num::Decimal(d) => Num::Decimal(-d),
            Num::Float(f) => Num::Float(-f),
            Num::Double(d) => Num::Double(-d),
        }
    }

    fn map(self, int: fn(i128) -> i128, dec: fn(Decimal) -> Decimal, float: fn(f64) -> f64) -> Num {
        match self {
            Num::Integer(i) => Num::Integer(int(i)),
            Num::Decimal(d) => Num::Decimal(dec(d)),
            Num::Float(f) => Num::Float(float(f64::from(f)) as f32),
            Num::Double(d) => Num::Double(float(d)),
        }
    }
}

fn parse_float(lex: &str) -> Option<f64> {
    match lex {
        "INF" | "+INF" => Some(f64::INFINITY),
        "-INF" => Some(f64::NEG_INFINITY),
        "NaN" => Some(f64::NAN),
        _ if lex.contains(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E') => None,
        _ => lex.parse().ok(),
    }
}

fn canonical_decimal(d: Decimal) -> String {
    let s = d.normalize().to_string();
    if s.contains('.') { s } else { format!("{s}.0") }
}

fn canonical_double(d: f64) -> String {
    if d.is_nan() {
        return "NaN".to_owned();
    }
    if d.is_infinite() {
        return if d > 0.0 { "INF" } else { "-INF" }.to_owned();
    }
    let s = format!("{d:E}");
    match s.split_once('E') {
        Some((mantissa, exp)) if !mantissa.contains('.') => format!("{mantissa}.0E{exp}"),
        _ => s,
    }
}

pub(crate) fn numeric(t: &Term) -> Option<Num> {
    t.as_literal().and_then(Num::from_literal)
}

fn boolean(b: bool) -> Term {
    Term::Literal(Literal::typed(if b { "true" } else { "false" }, XSD_BOOLEAN))
}

fn integer(i: i128) -> Term {
    Num::Integer(i).to_term()
}

/// The effective boolean value of a term.
pub(crate) fn ebv(t: &Term) -> Result<bool, ()> {
    let l = t.as_literal().ok_or(())?;
    match l.datatype() {
        XSD_BOOLEAN => match l.lexical_form() {
            "true" | "1" => Ok(true),
            _ => Ok(false),
        },
        XSD_STRING => Ok(!l.lexical_form().is_empty()),
        _ => match Num::from_literal(l) {
            Some(n) => Ok(match n {
                Num::Integer(i) => i != 0,
                Num::Decimal(d) => !d.is_zero(),
                Num::Float(f) => f != 0.0 && !f.is_nan(),
                Num::Double(d) => d != 0.0 && !d.is_nan(),
            }),
            None if XSD_INTEGER_TYPES.contains(&l.datatype())
                || [XSD_DECIMAL, XSD_DOUBLE, XSD_FLOAT].contains(&l.datatype()) =>
            {
                Ok(false)
            },
            None => Err(()),
        },
    }
}

/// A string literal: simple, `xsd:string` or language-tagged.
fn string_literal(t: &Term) -> Result<&Literal, ()> {
    match t.as_literal() {
        Some(l) if l.is_simple() || l.language().is_some() => Ok(l),
        _ => Err(()),
    }
}

/// A literal with the lexical form `s` and the language tag of `like`.
fn like(like: &Literal, s: impl Into<String>) -> Term {
    match like.language() {
        Some(lang) => Term::Literal(Literal::lang_string(s, lang, like.direction())),
        None => Term::Literal(Literal::string(s)),
    }
}

/// Whether two string arguments are compatible (SPARQL 17.4.3.1.1).
fn compatible(a: &Literal, b: &Literal) -> bool {
    b.language().is_none() || a.language() == b.language()
}

/// A parsed `xsd:dateTime`: the instant in seconds, for comparisons, and its parts.
#[derive(Debug, Clone, PartialEq)]
struct DateTime {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: Decimal,
    /// The offset in minutes, if any.
    tz: Option<i32>,
}

impl DateTime {
    fn parse(lex: &str) -> Option<DateTime> {
        let (date, time) = lex.split_once('T')?;
        let neg = date.starts_with('-');
        let date = date.trim_start_matches('-');
        let mut parts = date.splitn(3, '-');
        let year: i64 = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        let (time, tz) = if let Some(t) = time.strip_suffix('Z') {
            (t, Some(0))
        } else if let Some(pos) = time.rfind(['+', '-']) {
            let (clock, zone) = time.split_at(pos);
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let (hours, mins) = zone[1..].split_once(':')?;
            (
                clock,
                Some(sign * (hours.parse::<i32>().ok()? * 60 + mins.parse::<i32>().ok()?)),
            )
        } else {
            (time, None)
        };
        let mut t = time.splitn(3, ':');
        let hour = t.next()?.parse().ok()?;
        let minute = t.next()?.parse().ok()?;
        let second = Decimal::from_str(t.next()?).ok()?;
        Some(DateTime {
            year: if neg { -year } else { year },
            month,
            day,
            hour,
            minute,
            second,
            tz,
        })
    }

    /// Seconds since an epoch, treating a missing time zone as UTC.
    fn instant(&self) -> Decimal {
        let (y, m) = if self.month <= 2 {
            (self.year - 1, i64::from(self.month) + 9)
        } else {
            (self.year, i64::from(self.month) - 3)
        };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * m + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe;
        let minutes =
            days * 1440 + i64::from(self.hour) * 60 + i64::from(self.minute) - i64::from(self.tz.unwrap_or(0));
        Decimal::from(minutes) * Decimal::from(60) + self.second
    }
}

fn date_time(t: &Term) -> Result<DateTime, ()> {
    match t.as_literal() {
        Some(l) if l.datatype() == XSD_DATE_TIME => DateTime::parse(l.lexical_form()).ok_or(()),
        _ => Err(()),
    }
}

/// The SPARQL `=` operator.
pub(crate) fn equal(a: &Term, b: &Term) -> Result<bool, ()> {
    if let (Some(x), Some(y)) = (numeric(a), numeric(b)) {
        return Ok(Num::compare(x, y) == Some(Ordering::Equal));
    }
    if let (Ok(x), Ok(y)) = (date_time(a), date_time(b)) {
        return Ok(x.instant() == y.instant());
    }
    if a == b {
        return Ok(true);
    }
    match (a, b) {
        (Term::Literal(x), Term::Literal(y)) => {
            let known = |l: &Literal| {
                l.is_simple()
                    || l.language().is_some()
                    || l.datatype() == XSD_BOOLEAN
                    || numeric(&Term::Literal(l.clone())).is_some()
            };
            if known(x) && known(y) { Ok(false) } else { Err(()) }
        },
        (Term::Triple(x), Term::Triple(y)) => {
            Ok(equal(&x.subject, &y.subject)? && equal(&x.predicate, &y.predicate)? && equal(&x.object, &y.object)?)
        },
        _ => Ok(false),
    }
}

/// The SPARQL `<` comparison.
fn compare(a: &Term, b: &Term) -> Result<Ordering, ()> {
    if let (Some(x), Some(y)) = (numeric(a), numeric(b)) {
        return Num::compare(x, y).ok_or(());
    }
    if let (Ok(x), Ok(y)) = (date_time(a), date_time(b)) {
        return Ok(x.instant().cmp(&y.instant()));
    }
    match (a.as_literal(), b.as_literal()) {
        (Some(x), Some(y)) if x.is_simple() && y.is_simple() => Ok(x.lexical_form().cmp(y.lexical_form())),
        (Some(x), Some(y)) if x.datatype() == XSD_BOOLEAN && y.datatype() == XSD_BOOLEAN => Ok(ebv(a)?.cmp(&ebv(b)?)),
        (Some(x), Some(y)) if x.language().is_some() && x.language() == y.language() => {
            Ok(x.lexical_form().cmp(y.lexical_form()))
        },
        _ => Err(()),
    }
}

/// The order of `MIN` and `MAX`: the SPARQL `ORDER BY` order, extended to all terms.
pub(crate) fn order(a: &Term, b: &Term) -> Ordering {
    fn kind(t: &Term) -> u8 {
        match t {
            Term::BlankNode(_) => 0,
            Term::Iri(_) => 1,
            Term::Literal(_) => 2,
            Term::Triple(_) => 3,
        }
    }
    kind(a)
        .cmp(&kind(b))
        .then_with(|| compare(a, b).unwrap_or(Ordering::Equal))
        .then_with(|| a.cmp(b))
}

impl EvalContext {
    pub(crate) fn eval(&mut self, expr: &Expression<Slot>, sol: &[Option<Term>]) -> Value {
        use Expression as E;
        match expr {
            E::Var(v) => sol.get(*v).cloned().flatten().ok_or(()),
            E::Constant(t) => Ok(t.clone()),
            E::Or(left, right) => {
                let l = self.eval(left, sol).and_then(|t| ebv(&t));
                let r = self.eval(right, sol).and_then(|t| ebv(&t));
                match (l, r) {
                    (Ok(true), _) | (_, Ok(true)) => Ok(boolean(true)),
                    (Ok(false), Ok(false)) => Ok(boolean(false)),
                    _ => Err(()),
                }
            },
            E::And(left, right) => {
                let l = self.eval(left, sol).and_then(|t| ebv(&t));
                let r = self.eval(right, sol).and_then(|t| ebv(&t));
                match (l, r) {
                    (Ok(false), _) | (_, Ok(false)) => Ok(boolean(false)),
                    (Ok(true), Ok(true)) => Ok(boolean(true)),
                    _ => Err(()),
                }
            },
            E::Equal(a, b) => Ok(boolean(equal(&self.eval(a, sol)?, &self.eval(b, sol)?)?)),
            E::NotEqual(a, b) => Ok(boolean(!equal(&self.eval(a, sol)?, &self.eval(b, sol)?)?)),
            E::Less(a, b) => self.compare(a, b, sol, |o| o == Ordering::Less),
            E::Greater(a, b) => self.compare(a, b, sol, |o| o == Ordering::Greater),
            E::LessOrEqual(a, b) => self.compare(a, b, sol, |o| o != Ordering::Greater),
            E::GreaterOrEqual(a, b) => self.compare(a, b, sol, |o| o != Ordering::Less),
            E::In(a, list) => self.eval_in(a, list, sol).map(boolean),
            E::NotIn(a, list) => self.eval_in(a, list, sol).map(|b| boolean(!b)),
            E::Add(a, b) => self.arith(a, b, sol, Num::add),
            E::Subtract(a, b) => self.arith(a, b, sol, Num::subtract),
            E::Multiply(a, b) => self.arith(a, b, sol, Num::multiply),
            E::Divide(a, b) => self.arith(a, b, sol, Num::divide),
            E::UnaryPlus(a) => numeric(&self.eval(a, sol)?).map(Num::to_term).ok_or(()),
            E::UnaryMinus(a) => numeric(&self.eval(a, sol)?).map(|n| n.negate().to_term()).ok_or(()),
            E::Not(a) => Ok(boolean(!ebv(&self.eval(a, sol)?)?)),
            E::Triple(subj, pred, obj) => {
                let triple = Triple::new(self.eval(subj, sol)?, self.eval(pred, sol)?, self.eval(obj, sol)?);
                if triple.is_valid() {
                    Ok(Term::from(triple))
                } else {
                    Err(())
                }
            },
            E::Call(Function::Builtin(BuiltinFunction::If), args) => {
                if ebv(&self.eval(&args[0], sol)?)? {
                    self.eval(&args[1], sol)
                } else {
                    self.eval(&args[2], sol)
                }
            },
            E::Call(Function::Builtin(f), args) => {
                let args = args.iter().map(|a| self.eval(a, sol)).collect::<Result<Vec<_>, _>>()?;
                self.builtin(*f, &args)
            },
            E::Call(Function::Iri(iri), args) => {
                let args = args.iter().map(|a| self.eval(a, sol)).collect::<Result<Vec<_>, _>>()?;
                match args.as_slice() {
                    [arg] => cast(iri, arg),
                    _ => Err(()),
                }
            },
        }
    }

    fn compare(
        &mut self,
        left: &Expression<Slot>,
        right: &Expression<Slot>,
        sol: &[Option<Term>],
        test: fn(Ordering) -> bool,
    ) -> Value {
        let (x, y) = (self.eval(left, sol)?, self.eval(right, sol)?);
        Ok(boolean(test(compare(&x, &y)?)))
    }

    fn arith(
        &mut self,
        left: &Expression<Slot>,
        right: &Expression<Slot>,
        sol: &[Option<Term>],
        op: fn(Num, Num) -> Option<Num>,
    ) -> Value {
        let x = numeric(&self.eval(left, sol)?).ok_or(())?;
        let y = numeric(&self.eval(right, sol)?).ok_or(())?;
        op(x, y).map(Num::to_term).ok_or(())
    }

    fn eval_in(&mut self, a: &Expression<Slot>, list: &[Expression<Slot>], sol: &[Option<Term>]) -> Result<bool, ()> {
        let x = self.eval(a, sol)?;
        let mut error = false;
        for e in list {
            match self.eval(e, sol).and_then(|y| equal(&x, &y)) {
                Ok(true) => return Ok(true),
                Ok(false) => {},
                Err(()) => error = true,
            }
        }
        if error { Err(()) } else { Ok(false) }
    }

    fn builtin(&mut self, func: BuiltinFunction, args: &[Term]) -> Value {
        use BuiltinFunction as B;
        let arg = |n: usize| args.get(n).ok_or(());
        let lit = |n: usize| arg(n).and_then(|t| t.as_literal().ok_or(()));
        let string = |n: usize| arg(n).and_then(string_literal);
        match func {
            B::Str => match arg(0)? {
                Term::Iri(i) => Ok(Term::Literal(Literal::string(i.clone()))),
                Term::Literal(l) => Ok(Term::Literal(Literal::string(l.lexical_form()))),
                _ => Err(()),
            },
            B::Lang => Ok(Term::Literal(Literal::string(lit(0)?.language().unwrap_or_default()))),
            B::LangDir => Ok(Term::Literal(Literal::string(
                lit(0)?.direction().map(|d| d.to_string()).unwrap_or_default(),
            ))),
            B::LangMatches => {
                let tag = lit(0)?.lexical_form().to_ascii_lowercase();
                let range = lit(1)?.lexical_form().to_ascii_lowercase();
                Ok(boolean(if range == "*" {
                    !tag.is_empty()
                } else {
                    tag == range || tag.starts_with(&format!("{range}-"))
                }))
            },
            B::Datatype => Ok(Term::Iri(lit(0)?.datatype().to_owned())),
            B::Iri => match arg(0)? {
                Term::Iri(i) => Ok(Term::Iri(i.clone())),
                Term::Literal(l) if l.is_simple() => Ok(Term::Iri(self.resolve(l.lexical_form())?)),
                _ => Err(()),
            },
            B::Bnode => match args.first() {
                None => Ok(self.fresh_blank_node()),
                Some(t) => {
                    let label = string_literal(t)?.lexical_form().to_owned();
                    Ok(self.labelled_blank_node(&label))
                },
            },
            B::Abs => numeric(arg(0)?)
                .map(|n| n.map(i128::abs, |d| d.abs(), f64::abs).to_term())
                .ok_or(()),
            B::Ceil => numeric(arg(0)?)
                .map(|n| n.map(|i| i, |d| d.ceil(), f64::ceil).to_term())
                .ok_or(()),
            B::Floor => numeric(arg(0)?)
                .map(|n| n.map(|i| i, |d| d.floor(), f64::floor).to_term())
                .ok_or(()),
            B::Round => numeric(arg(0)?)
                .map(|n| {
                    n.map(|i| i, |d| (d + Decimal::new(5, 1)).floor(), |f| (f + 0.5).floor())
                        .to_term()
                })
                .ok_or(()),
            B::Concat => {
                let parts = (0..args.len()).map(string).collect::<Result<Vec<_>, _>>()?;
                let s: String = parts.iter().map(|l| l.lexical_form()).collect();
                match parts.first() {
                    Some(first)
                        if parts
                            .iter()
                            .all(|p| p.language() == first.language() && p.direction() == first.direction()) =>
                    {
                        Ok(like(first, s))
                    },
                    _ => Ok(Term::Literal(Literal::string(s))),
                }
            },
            B::SubStr => {
                let s = string(0)?;
                let start = numeric(arg(1)?).ok_or(())?.to_f64().round();
                let chars: Vec<char> = s.lexical_form().chars().collect();
                let end = match args.get(2) {
                    Some(len) => start + numeric(len).ok_or(())?.to_f64().round(),
                    None => f64::INFINITY,
                };
                let out: String = chars
                    .iter()
                    .enumerate()
                    .filter(|(n, _)| {
                        let pos = (*n + 1) as f64;
                        pos >= start && pos < end
                    })
                    .map(|(_, c)| *c)
                    .collect();
                Ok(like(s, out))
            },
            B::StrLen => Ok(integer(string(0)?.lexical_form().chars().count() as i128)),
            B::UCase => {
                let s = string(0)?;
                Ok(like(s, s.lexical_form().to_uppercase()))
            },
            B::LCase => {
                let s = string(0)?;
                Ok(like(s, s.lexical_form().to_lowercase()))
            },
            B::EncodeForUri => {
                let mut out = String::new();
                for b in string(0)?.lexical_form().bytes() {
                    if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                        out.push(char::from(b));
                    } else {
                        out.push_str(&format!("%{b:02X}"));
                    }
                }
                Ok(Term::Literal(Literal::string(out)))
            },
            B::Contains | B::StrStarts | B::StrEnds => {
                let (first, second) = (string(0)?, string(1)?);
                if !compatible(first, second) {
                    return Err(());
                }
                let (x, y) = (first.lexical_form(), second.lexical_form());
                Ok(boolean(match func {
                    B::Contains => x.contains(y),
                    B::StrStarts => x.starts_with(y),
                    _ => x.ends_with(y),
                }))
            },
            B::StrBefore | B::StrAfter => {
                let (first, second) = (string(0)?, string(1)?);
                if !compatible(first, second) {
                    return Err(());
                }
                let (x, y) = (first.lexical_form(), second.lexical_form());
                Ok(match x.find(y) {
                    None => Term::Literal(Literal::string("")),
                    Some(pos) if func == B::StrBefore => like(first, &x[..pos]),
                    Some(pos) => like(first, &x[pos + y.len()..]),
                })
            },
            B::Year | B::Month | B::Day | B::Hours | B::Minutes => {
                let dt = date_time(arg(0)?)?;
                Ok(integer(match func {
                    B::Year => i128::from(dt.year),
                    B::Month => i128::from(dt.month),
                    B::Day => i128::from(dt.day),
                    B::Hours => i128::from(dt.hour),
                    _ => i128::from(dt.minute),
                }))
            },
            B::Seconds => Ok(Num::Decimal(date_time(arg(0)?)?.second).to_term()),
            B::Timezone => {
                let tz = date_time(arg(0)?)?.tz.ok_or(())?;
                let sign = if tz < 0 { "-" } else { "" };
                let (h, m) = (tz.abs() / 60, tz.abs() % 60);
                let mut s = format!("{sign}PT");
                if h > 0 {
                    s.push_str(&format!("{h}H"));
                }
                if m > 0 || h == 0 {
                    s.push_str(&format!("{m}M"));
                }
                if tz == 0 {
                    s = "PT0S".to_owned();
                }
                Ok(Term::Literal(Literal::typed(s, XSD_DAY_TIME_DURATION)))
            },
            B::Tz => {
                let l = lit(0)?;
                date_time(arg(0)?)?;
                let lex = l.lexical_form();
                let tz = if lex.ends_with('Z') {
                    "Z".to_owned()
                } else {
                    match lex.rfind(['+', '-']) {
                        Some(pos) if pos > lex.find('T').unwrap_or(0) => lex[pos..].to_owned(),
                        _ => String::new(),
                    }
                };
                Ok(Term::Literal(Literal::string(tz)))
            },
            B::Now => Ok(Term::Literal(Literal::typed(self.now.clone(), XSD_DATE_TIME))),
            B::Uuid => Ok(Term::Iri(format!("urn:uuid:{}", self.uuid()))),
            B::StrUuid => Ok(Term::Literal(Literal::string(self.uuid()))),
            B::If => Err(()),
            B::StrLang => {
                let s = lit(0)?;
                if !s.is_simple() {
                    return Err(());
                }
                Ok(Term::Literal(Literal::lang_string(
                    s.lexical_form(),
                    &lang_tag(lit(1)?)?,
                    None,
                )))
            },
            B::StrLangDir => {
                let s = lit(0)?;
                if !s.is_simple() {
                    return Err(());
                }
                let dir = match lit(2)?.lexical_form() {
                    "ltr" => Direction::Ltr,
                    "rtl" => Direction::Rtl,
                    _ => return Err(()),
                };
                Ok(Term::Literal(Literal::lang_string(
                    s.lexical_form(),
                    &lang_tag(lit(1)?)?,
                    Some(dir),
                )))
            },
            B::StrDt => {
                let s = lit(0)?;
                if !s.is_simple() {
                    return Err(());
                }
                match arg(1)? {
                    Term::Iri(dt) => Ok(Term::Literal(Literal::typed(s.lexical_form(), dt.clone()))),
                    _ => Err(()),
                }
            },
            B::SameTerm => Ok(boolean(arg(0)? == arg(1)?)),
            B::IsIri => Ok(boolean(arg(0)?.is_iri())),
            B::IsBlank => Ok(boolean(arg(0)?.is_blank_node())),
            B::IsLiteral => Ok(boolean(arg(0)?.is_literal())),
            B::IsNumeric => Ok(boolean(numeric(arg(0)?).is_some())),
            B::IsTriple => Ok(boolean(arg(0)?.is_triple())),
            B::HasLang => Ok(boolean(lit(0)?.language().is_some())),
            B::HasLangDir => Ok(boolean(lit(0)?.direction().is_some())),
            B::Regex => {
                let s = string(0)?;
                let re = regex(lit(1)?, args.get(2))?;
                Ok(boolean(re.is_match(s.lexical_form())))
            },
            B::Replace => {
                let s = string(0)?;
                let re = regex(lit(1)?, args.get(3))?;
                let replacement = xpath_replacement(lit(2)?.lexical_form())?;
                Ok(like(
                    s,
                    re.replace_all(s.lexical_form(), replacement.as_str()).into_owned(),
                ))
            },
            B::Triple => {
                let t = Triple::new(arg(0)?.clone(), arg(1)?.clone(), arg(2)?.clone());
                if t.is_valid() { Ok(Term::from(t)) } else { Err(()) }
            },
            B::Subject => Ok(arg(0)?.as_triple().ok_or(())?.subject.clone()),
            B::Predicate => Ok(arg(0)?.as_triple().ok_or(())?.predicate.clone()),
            B::Object => Ok(arg(0)?.as_triple().ok_or(())?.object.clone()),
        }
    }
}

fn lang_tag(l: &Literal) -> Result<String, ()> {
    let tag = l.lexical_form();
    let valid = !tag.is_empty()
        && tag
            .split('-')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric()));
    if valid && l.is_simple() {
        Ok(tag.to_owned())
    } else {
        Err(())
    }
}

/// Translates an XPath replacement string (`$1`, `\$`, `\\`) to the syntax of the `regex` crate.
fn xpath_replacement(s: &str) -> Result<String, ()> {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('$') => out.push_str("$$"),
                Some('\\') => out.push('\\'),
                _ => return Err(()),
            },
            '$' => {
                let mut group = String::new();
                while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                    group.push(*d);
                    chars.next();
                }
                if group.is_empty() {
                    return Err(());
                }
                out.push_str(&format!("${{{group}}}"));
            },
            c => out.push(c),
        }
    }
    Ok(out)
}

fn regex(pattern: &Literal, flags: Option<&Term>) -> Result<Regex, ()> {
    if !pattern.is_simple() {
        return Err(());
    }
    let flags = match flags {
        Some(Term::Literal(f)) if f.is_simple() => f.lexical_form().to_owned(),
        Some(_) => return Err(()),
        None => String::new(),
    };
    let mut prefix = String::new();
    for c in flags.chars() {
        match c {
            'i' | 'm' | 's' | 'x' => prefix.push(c),
            'q' => return Regex::new(&regex::escape(pattern.lexical_form())).map_err(|_| ()),
            _ => return Err(()),
        }
    }
    let re = if prefix.is_empty() {
        pattern.lexical_form().to_owned()
    } else {
        format!("(?{prefix}){}", pattern.lexical_form())
    };
    Regex::new(&re).map_err(|_| ())
}

/// The XSD casts: `xsd:integer(?x)` and the other constructor functions.
fn cast(datatype: &str, t: &Term) -> Value {
    let (lex, num, is_bool) = match t {
        Term::Literal(l) => (
            l.lexical_form().to_owned(),
            Num::from_literal(l),
            l.datatype() == XSD_BOOLEAN,
        ),
        Term::Iri(i) if datatype == XSD_STRING => (i.clone(), None, false),
        _ => return Err(()),
    };
    let bool_value = if is_bool { Some(ebv(t)?) } else { None };
    match datatype {
        XSD_STRING => Ok(Term::Literal(Literal::string(lex))),
        XSD_BOOLEAN => {
            let b = match (bool_value, num) {
                (Some(b), _) => b,
                (None, Some(n)) => ebv(&n.to_term())?,
                (None, None) => match lex.trim() {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    _ => return Err(()),
                },
            };
            Ok(boolean(b))
        },
        XSD_INTEGER => {
            let n = match (num, bool_value) {
                (Some(Num::Integer(i)), _) => i,
                (Some(n), _) => {
                    let d = n.to_decimal().ok_or(())?.trunc();
                    d.to_i128().ok_or(())?
                },
                (None, Some(b)) => i128::from(b),
                (None, None) => lex
                    .trim()
                    .strip_prefix('+')
                    .unwrap_or(lex.trim())
                    .parse()
                    .map_err(|_| ())?,
            };
            Ok(integer(n))
        },
        XSD_DECIMAL => {
            let d = match (num, bool_value) {
                (Some(n), _) => n.to_decimal().ok_or(())?,
                (None, Some(b)) => Decimal::from(u8::from(b)),
                (None, None) => Decimal::from_str(lex.trim()).map_err(|_| ())?,
            };
            Ok(Num::Decimal(d).to_term())
        },
        XSD_DOUBLE | XSD_FLOAT => {
            let f = match (num, bool_value) {
                (Some(n), _) => n.to_f64(),
                (None, Some(b)) => f64::from(u8::from(b)),
                (None, None) => parse_float(lex.trim()).ok_or(())?,
            };
            Ok(if datatype == XSD_DOUBLE {
                Num::Double(f).to_term()
            } else {
                Num::Float(f as f32).to_term()
            })
        },
        XSD_DATE_TIME => {
            DateTime::parse(&lex).ok_or(())?;
            Ok(Term::Literal(Literal::typed(lex, XSD_DATE_TIME)))
        },
        _ => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(lex: &str, dt: &str) -> Term {
        Term::Literal(Literal::typed(lex, dt))
    }

    #[test]
    fn xpath_replacements() {
        assert_eq!(xpath_replacement("$1a\\$").unwrap(), "${1}a$$");
        assert!(xpath_replacement("$").is_err());
    }

    #[test]
    fn integer_division_is_decimal() {
        let r = Num::divide(Num::Integer(1), Num::Integer(4)).unwrap().to_term();
        assert_eq!(r, lit("0.25", XSD_DECIMAL));
    }

    #[test]
    fn numbers_compare_by_value() {
        assert!(equal(&lit("01", XSD_INTEGER), &lit("1.0", XSD_DECIMAL)).unwrap());
    }

    #[test]
    fn doubles_have_canonical_forms() {
        assert_eq!(canonical_double(1.0), "1.0E0");
        assert_eq!(canonical_double(1500.0), "1.5E3");
    }

    #[test]
    fn date_times_compare_across_time_zones() {
        let a = DateTime::parse("2020-01-01T12:00:00Z").unwrap();
        let b = DateTime::parse("2020-01-01T13:00:00+01:00").unwrap();
        assert_eq!(a.instant(), b.instant());
    }
}

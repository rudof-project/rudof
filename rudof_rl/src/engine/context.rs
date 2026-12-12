//! The state that the evaluation of one rule set shares.

use crate::term::Term;
use rudof_iri::IriS;
use std::collections::{HashMap, HashSet};

pub(crate) struct EvalContext {
    /// The value of `NOW()`, the same for the whole evaluation.
    pub now: String,
    base: Option<IriS>,
    /// Fresh blank nodes are `<prefix><n>`. No blank node of the input starts with the prefix.
    prefix: String,
    next_blank_node: usize,
    /// The blank nodes of `BNODE(label)` in the current solution.
    labelled: HashMap<String, Term>,
    random: u64,
}

impl EvalContext {
    pub fn new(base: Option<&str>, used_labels: &HashSet<String>) -> Self {
        let mut prefix = "rl".to_owned();
        while used_labels.iter().any(|l| l.starts_with(&prefix)) {
            prefix.push('x');
        }
        let (now, seed) = now();
        EvalContext {
            now,
            base: base.and_then(|b| IriS::new(b).ok()),
            prefix,
            next_blank_node: 0,
            labelled: HashMap::new(),
            random: seed | 1,
        }
    }

    pub fn fresh_blank_node(&mut self) -> Term {
        self.next_blank_node += 1;
        Term::BlankNode(format!("{}{}", self.prefix, self.next_blank_node))
    }

    /// `BNODE(label)`: the same blank node for the same label within one solution.
    pub fn labelled_blank_node(&mut self, label: &str) -> Term {
        if let Some(t) = self.labelled.get(label) {
            return t.clone();
        }
        let t = self.fresh_blank_node();
        self.labelled.insert(label.to_owned(), t.clone());
        t
    }

    /// Starts the evaluation of an expression on a new solution.
    pub fn new_solution(&mut self) {
        self.labelled.clear();
    }

    pub fn resolve(&self, iri: &str) -> Result<String, ()> {
        let resolved = match &self.base {
            Some(base) => base.resolve_str(iri),
            None => IriS::new(iri),
        };
        resolved.map(|i| i.as_str().to_owned()).map_err(|_| ())
    }

    /// A version 4 UUID from a xorshift generator. It does not need to be
    /// unpredictable, only different on each call.
    pub fn uuid(&mut self) -> String {
        let mut next = || {
            self.random ^= self.random << 13;
            self.random ^= self.random >> 7;
            self.random ^= self.random << 17;
            self.random
        };
        let (a, b) = (next(), next());
        let bytes: Vec<u8> = a.to_be_bytes().into_iter().chain(b.to_be_bytes()).collect();
        let hex = |r: std::ops::Range<usize>| bytes[r].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let version = format!("4{}", &hex(6..8)[1..]);
        let variant = format!("{:x}{}", 8 | (bytes[8] & 0x3), &hex(8..10)[1..]);
        format!("{}-{}-{version}-{variant}-{}", hex(0..4), hex(4..6), hex(10..16))
    }
}

/// The current time as an `xsd:dateTime` in UTC, and a seed for `UUID()`.
#[cfg(not(target_family = "wasm"))]
fn now() -> (String, u64) {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = elapsed.as_secs();
    let millis = elapsed.subsec_millis();
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rest = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    let now = format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rest / 3600,
        (rest / 60) % 60,
        rest % 60
    );
    (now, secs ^ u64::from(elapsed.subsec_nanos()) << 20)
}

/// `wasm32-unknown-unknown` has no clock, so `NOW()` is the Unix epoch there.
#[cfg(target_family = "wasm")]
fn now() -> (String, u64) {
    ("1970-01-01T00:00:00Z".to_owned(), 0x9E37_79B9_7F4A_7C15)
}

/// The civil date of a number of days since 1970-01-01 (Howard Hinnant's algorithm).
#[cfg(not(target_family = "wasm"))]
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_are_version_4() {
        let mut ctx = EvalContext::new(None, &HashSet::new());
        let u = ctx.uuid();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert_ne!(u, ctx.uuid());
    }

    #[test]
    fn fresh_blank_nodes_avoid_input_labels() {
        let used = HashSet::from(["rl1".to_owned()]);
        let mut ctx = EvalContext::new(None, &used);
        assert_ne!(ctx.fresh_blank_node(), Term::BlankNode("rl1".to_owned()));
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }
}

//! Translates triple expressions to counts of values, which SHACL can represent.
//!
//! 1. An expression is a list of alternatives. An alternative has a range for each property, and
//!    the ranges do not depend on each other.
//! 2. In an alternative, each value of a path matches one of its properties. By the theorem of
//!    Hall, there is a way to do it if, for each set of properties, there are enough values that
//!    match one of them, and not too many values that only match them.

use crate::stem::is_variant;
use crate::{Cardinality, NodeKind, Path, Property, Stem, TripleExpr, Value, ValueConstraint};
use rudof_rdf::rdf_core::vocabs::RdfVocab;
use std::collections::{BTreeMap, BTreeSet};

/// The alternatives in the result of a translation, at most.
const MAX_ALTERNATIVES: usize = 64;
/// The combinations to try in a translation, at most.
const MAX_COMBINATIONS: usize = 1_000;
/// The properties of an alternative with the same path, at most.
const MAX_REPETITIONS: usize = 8;

/// The number of values of a path that satisfy a constraint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    /// All the values satisfy the constraint.
    All(Path, Property),
    /// Other values may not satisfy it, as in `sh:qualifiedValueShape`.
    Qualified(Path, Property),
}

impl Count {
    pub(crate) fn path(&self) -> &Path {
        let (Count::All(path, _) | Count::Qualified(path, _)) = self;
        path
    }
}

fn is_zero(cardinality: Cardinality) -> bool {
    cardinality.max() == Some(0)
}

/// One property of each expression, with the number of values for it.
type Alternative = BTreeMap<(Path, Constraints), Cardinality>;

/// The constraint on the value, and the one on the triple.
type Constraints = (ValueConstraint, ValueConstraint);

/// The counts that represent the expression. One of the lists must hold.
///
/// The error says why SHACL cannot represent the expression.
pub(crate) fn translate(expression: &TripleExpr) -> Result<Vec<Vec<Count>>, String> {
    let paths = expression.paths();
    let has_overlaps = paths.iter().any(|a| paths.iter().any(|b| a != b && a.overlaps(b)));
    if has_overlaps {
        return Err(format!(
            "the triple expression {expression}, because several of its paths match the same triples"
        ));
    }
    let alternatives = alternatives(expression)?;
    if alternatives.len() > MAX_ALTERNATIVES {
        return Err(too_many(expression));
    }
    alternatives
        .iter()
        .map(|alternative| {
            let mut counts = Vec::new();
            for path in &paths {
                let properties: Vec<_> = alternative
                    .iter()
                    .filter(|((p, _), cardinality)| p == path && !is_zero(**cardinality))
                    .map(|((_, constraints), cardinality)| (constraints, *cardinality))
                    .collect();
                if properties.len() > MAX_REPETITIONS {
                    return Err(too_many(expression));
                }
                add_counts(path, &properties, &mut counts);
            }
            Ok(counts)
        })
        .collect()
}

fn too_many(expression: &TripleExpr) -> String {
    format!("the triple expression {expression}, because it has too many combinations")
}

fn alternatives(expression: &TripleExpr) -> Result<Vec<Alternative>, String> {
    let (alternatives, cardinality) = match expression {
        TripleExpr::Property(path, property) => {
            let key = (path.clone(), (property.value().clone(), property.triple().clone()));
            return Ok(vec![Alternative::from([(key, property.cardinality())])]);
        },
        TripleExpr::EachOf(members, cardinality) => {
            let mut result = vec![Alternative::new()];
            for member in members {
                result = product(&result, &alternatives(member)?).ok_or_else(|| too_many(expression))?;
            }
            (result, *cardinality)
        },
        TripleExpr::OneOf(members, cardinality) => {
            let mut result = Vec::new();
            for member in members {
                result.extend(alternatives(member)?);
            }
            (result, *cardinality)
        },
    };
    let alternatives = simplify(alternatives);
    if cardinality == Cardinality::ONE {
        return Ok(alternatives);
    }
    Ok(simplify(repeat(&alternatives, cardinality, expression)?))
}

fn plus(a: &Alternative, b: &Alternative) -> Alternative {
    let mut sum = a.clone();
    for (key, cardinality) in b {
        sum.entry(key.clone())
            .and_modify(|previous| *previous = previous.plus(*cardinality))
            .or_insert(*cardinality);
    }
    sum
}

/// `None` if the result is too big.
fn product(a: &[Alternative], b: &[Alternative]) -> Option<Vec<Alternative>> {
    if a.len() * b.len() > MAX_COMBINATIONS {
        return None;
    }
    let sums = a.iter().flat_map(|a| b.iter().map(|b| plus(a, b)));
    Some(simplify(sums.collect()))
}

/// Joins the alternatives that only have a different range for one property.
fn simplify(alternatives: Vec<Alternative>) -> Vec<Alternative> {
    let mut result: Vec<Alternative> = Vec::new();
    for mut alternative in alternatives {
        alternative.retain(|_, cardinality| !is_zero(*cardinality));
        while let Some((i, joined)) = result
            .iter()
            .enumerate()
            .find_map(|(i, other)| Some((i, join(other, &alternative)?)))
        {
            result.remove(i);
            alternative = joined;
        }
        result.push(alternative);
    }
    result.sort();
    result
}

fn join(a: &Alternative, b: &Alternative) -> Option<Alternative> {
    let zero = Cardinality::new(0, Some(0));
    let mut joined = Alternative::new();
    let (mut a_in_b, mut b_in_a, mut differences) = (true, true, Vec::new());
    for key in a.keys().chain(b.keys()) {
        let (x, y) = (*a.get(key).unwrap_or(&zero), *b.get(key).unwrap_or(&zero));
        if x != y && !differences.contains(&key) {
            differences.push(key);
        }
        a_in_b &= y.includes(x);
        b_in_a &= x.includes(y);
        joined.insert(key.clone(), x);
    }
    if a_in_b || b_in_a {
        return Some(if a_in_b { b } else { a }.clone());
    }
    let [key] = differences.as_slice() else {
        return None;
    };
    let (x, y) = (*a.get(key).unwrap_or(&zero), *b.get(key).unwrap_or(&zero));
    joined.insert((*key).clone(), x.union(y)?);
    Some(joined)
}

/// A group that is repeated. Each repetition uses one of the alternatives.
fn repeat(
    alternatives: &[Alternative],
    cardinality: Cardinality,
    expression: &TripleExpr,
) -> Result<Vec<Alternative>, String> {
    let mut result = Vec::new();
    let mut combinations = 0;
    // The number of repetitions of the first alternatives, and their triples
    let mut pending = vec![(0, 0, Alternative::new())];
    while let Some((index, used, triples)) = pending.pop() {
        combinations += 1;
        if combinations > MAX_COMBINATIONS {
            return Err(too_many(expression));
        }
        let Some(alternative) = alternatives.get(index) else {
            result.push(triples);
            continue;
        };
        let is_last = index + 1 == alternatives.len();
        let missing = cardinality.min().saturating_sub(used);
        let Some(max) = cardinality.max() else {
            // The minimum is shared out. After it, the alternatives do not depend on each other.
            for min in if is_last { missing } else { 0 }..=missing {
                for repeated in repeat_one(alternative, Cardinality::new(min, None), expression)? {
                    pending.push((index + 1, used + min, plus(&triples, &repeated)));
                }
            }
            continue;
        };
        if is_last {
            let rest = Cardinality::new(missing, Some(max - used));
            let repeated = repeat_one(alternative, rest, expression)?;
            pending.extend(repeated.iter().map(|r| (index + 1, used, plus(&triples, r))));
        } else {
            for n in 0..=max - used {
                if n as usize > MAX_COMBINATIONS {
                    return Err(too_many(expression));
                }
                let repeated = repeat_one(alternative, Cardinality::new(n, Some(n)), expression)?;
                pending.extend(repeated.iter().map(|r| (index + 1, used + n, plus(&triples, r))));
            }
        }
    }
    Ok(result)
}

fn repeat_one(
    alternative: &Alternative,
    cardinality: Cardinality,
    expression: &TripleExpr,
) -> Result<Vec<Alternative>, String> {
    let times = |cardinality: Cardinality| -> Option<Alternative> {
        let repeated = alternative
            .iter()
            .map(|(key, own)| Some((key.clone(), own.times(cardinality)?)));
        repeated.collect()
    };
    let (min, max) = (cardinality.min(), cardinality.max());
    if max == Some(min) {
        return times(cardinality).map(|a| vec![a]).ok_or_else(|| too_many(expression));
    }
    let all_optional = alternative.values().copied().all(|own: Cardinality| own.min() == 0);
    if all_optional && max.is_some() {
        // The last repetition includes the others
        let last = Cardinality::new(max.unwrap_or(min), max);
        return times(last).map(|a| vec![a]).ok_or_else(|| too_many(expression));
    }

    // If there is one repetition or more, the ranges do not depend on each other in these cases:
    // all of them are optional, all of them are unbounded, or one of them is required or bounded,
    // and the others accept any number.
    let restricted: Vec<_> = alternative.values().filter(|own| **own != Cardinality::ANY).collect();
    let independent = all_optional
        || restricted.len() <= 1
        || alternative
            .values()
            .copied()
            .all(|own: Cardinality| own.max().is_none());
    let some = Cardinality::new(min.max(1), max);
    if independent && let Some(repeated) = times(some) {
        let mut result = vec![repeated];
        if min == 0 {
            result.push(Alternative::new());
        }
        return Ok(result);
    }
    match max {
        Some(max) if (max - min) as usize <= MAX_COMBINATIONS => (min..=max)
            .map(|n| times(Cardinality::new(n, Some(n))).ok_or_else(|| too_many(expression)))
            .collect(),
        Some(_) => Err(too_many(expression)),
        None if restricted.len() <= 1 => Err(format!(
            "the triple expression {expression}, because the number of values must be a multiple of another number"
        )),
        None => Err(format!(
            "the triple expression {expression}, because the numbers of values of its properties depend on each other"
        )),
    }
}

/// The counts of the values of a path, if each one matches one of the properties.
fn add_counts(path: &Path, properties: &[(&Constraints, Cardinality)], counts: &mut Vec<Count>) {
    if let [((value, triple), cardinality)] = properties {
        let property = Property::new(value.clone(), *cardinality).with_triple(triple.clone());
        counts.push(Count::All(path.clone(), property));
        return;
    }
    // The properties are different in their values, in their triples, or in both. In the last case,
    // the constraint is on the triple, which includes the value.
    let first = properties
        .first()
        .map(|((value, _), _)| value.clone())
        .unwrap_or_default();
    let same_value = properties.iter().all(|((value, _), _)| *value == first);
    let any_triple = properties.iter().all(|((_, triple), _)| triple.is_any());
    let common = if same_value { first } else { ValueConstraint::Any };
    let properties: Vec<(ValueConstraint, Cardinality)> = properties
        .iter()
        .map(|((value, triple), cardinality)| {
            let constraint = match (any_triple, same_value) {
                (true, _) => value.clone(),
                (false, true) => triple.clone(),
                (false, false) => Property::new(value.clone(), *cardinality)
                    .with_triple(triple.clone())
                    .triple_term(path),
            };
            (constraint, *cardinality)
        })
        .collect();
    let to_property = |constraint, cardinality| {
        if any_triple {
            Property::new(constraint, cardinality)
        } else {
            Property::new(common.clone(), cardinality).with_triple(constraint)
        }
    };
    let all = |constraint, cardinality| Count::All(path.clone(), to_property(constraint, cardinality));
    let sum = |set: &[usize]| {
        let zero = Cardinality::new(0, Some(0));
        set.iter().fold(zero, |sum, i| sum.plus(properties[*i].1))
    };
    let any_of = |set: &[usize]| ValueConstraint::or(set.iter().map(|i| properties[*i].0.clone()));
    let everything: Vec<usize> = (0..properties.len()).collect();
    let overlaps = |i: usize, j: usize| i != j && !are_disjoint(&properties[i].0, &properties[j].0);
    let disjoint = everything.iter().all(|i| everything.iter().all(|j| !overlaps(*i, *j)));
    let exact = properties.iter().all(|&(_, c)| c.max() == Some(c.min()));

    let total = sum(&everything);
    // With as many values as the sum of the minimums, no value is left
    let value = if disjoint && exact {
        ValueConstraint::Any
    } else {
        any_of(&everything)
    };
    // Another count already gives the minimum of the total
    let has_minimum = total.min() == 0
        || disjoint
        || properties
            .iter()
            .any(|&(ref value, c)| !value.is_any() && c.min() == total.min());
    let is_redundant = value.is_any() && (any_triple || common.is_any()) && total.max().is_none() && has_minimum;
    if !is_redundant {
        counts.push(all(value, total));
    }

    for set in connected_sets(properties.len(), overlaps) {
        if set.len() == properties.len() {
            continue;
        }
        let sum = sum(&set);
        let others = everything.iter().filter(|j| !set.contains(j));
        let overlapping: Vec<_> = others.filter(|j| set.iter().any(|i| overlaps(*i, **j))).collect();
        let mut add = |value: ValueConstraint, min: u32, max: Option<u32>| {
            if min > 0 || max.is_some() {
                let property = to_property(value, Cardinality::new(min, max));
                counts.push(Count::Qualified(path.clone(), property));
            }
        };
        if overlapping.is_empty() {
            add(any_of(&set), sum.min(), sum.max());
            continue;
        }
        let value = any_of(&set);
        // Every value satisfies it, so the total already has this minimum
        if !value.is_any() {
            add(value.clone(), sum.min(), None);
        }
        if !exact {
            let only = overlapping.into_iter().map(|j| properties[*j].0.clone().negate());
            add(ValueConstraint::and(only.chain([value])), 0, sum.max());
        }
    }
}

/// The sets of numbers below `n` that are connected. Other sets give no more information.
fn connected_sets(n: usize, connected: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let sets = (1..1usize << n).map(|bits| (0..n).filter(|i| bits & (1 << i) != 0).collect::<Vec<_>>());
    let mut sets: Vec<_> = sets
        .filter(|set| {
            let mut reached = vec![set[0]];
            let mut next = 0;
            while let Some(i) = reached.get(next).copied() {
                let new = set.iter().filter(|j| !reached.contains(j) && connected(i, **j));
                let new: Vec<_> = new.copied().collect();
                reached.extend(new);
                next += 1;
            }
            reached.len() == set.len()
        })
        .collect();
    sets.sort_by_key(Vec::len);
    sets
}

/// True if it is easy to see that no value satisfies both constraints.
pub(crate) fn are_disjoint(a: &ValueConstraint, b: &ValueConstraint) -> bool {
    if let ValueConstraint::Or(constraints) = a {
        return constraints.iter().all(|a| are_disjoint(a, b));
    }
    if let ValueConstraint::Or(constraints) = b {
        return constraints.iter().all(|b| are_disjoint(a, b));
    }
    // Not(x), and also Not(x or y)
    let negates = |a: &ValueConstraint, b: &ValueConstraint| match a {
        ValueConstraint::Not(not) => match &**not {
            ValueConstraint::Or(constraints) => constraints.contains(b) || **not == *b,
            not => *not == *b,
        },
        _ => false,
    };
    if negates(a, b) || negates(b, a) {
        return true;
    }
    a.conjuncts().into_iter().any(|a| {
        b.conjuncts().into_iter().any(|b| match (a, b) {
            _ if negates(a, b) || negates(b, a) => true,
            (ValueConstraint::Datatype(a), ValueConstraint::Datatype(b)) => a != b,
            (ValueConstraint::Values(a), ValueConstraint::Values(b)) => a.is_disjoint(b),
            (ValueConstraint::Values(values), other) | (other, ValueConstraint::Values(values)) => {
                values.iter().all(|value| rejects(other, value))
            },
            (ValueConstraint::Stem(a), ValueConstraint::Stem(b)) => a.is_disjoint(b),
            (ValueConstraint::Language(a), ValueConstraint::Language(b)) => a != b,
            (ValueConstraint::Language(lang), ValueConstraint::Stem(Stem::Language(stem)))
            | (ValueConstraint::Stem(Stem::Language(stem)), ValueConstraint::Language(lang)) => !is_variant(lang, stem),
            (ValueConstraint::Language(_) | ValueConstraint::Stem(Stem::Language(_)), ValueConstraint::Datatype(d))
            | (ValueConstraint::Datatype(d), ValueConstraint::Language(_) | ValueConstraint::Stem(Stem::Language(_))) => {
                ![RdfVocab::RDF_LANG_STRING, RdfVocab::RDF_DIR_LANG_STRING].contains(&d.as_str())
            },
            (ValueConstraint::Direction(a), ValueConstraint::Direction(b)) => a != b,
            (ValueConstraint::TripleTerm(a), ValueConstraint::TripleTerm(b)) => {
                let parts = a.parts().into_iter().zip(b.parts());
                parts.into_iter().any(|(a, b)| are_disjoint(a, b))
                    || a.asserted.zip(b.asserted).is_some_and(|(a, b)| a != b)
            },
            (ValueConstraint::Direction(_), ValueConstraint::Datatype(d))
            | (ValueConstraint::Datatype(d), ValueConstraint::Direction(_)) => {
                d.as_str() != RdfVocab::RDF_DIR_LANG_STRING
            },
            (a, b) => match (kinds(a), kinds(b)) {
                (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| !(*a && b)),
                _ => false,
            },
        })
    })
}

/// If the constraint accepts IRIs, blank nodes, literals and triple terms.
fn kinds(constraint: &ValueConstraint) -> Option<[bool; 4]> {
    match constraint {
        ValueConstraint::Datatype(_) | ValueConstraint::Language(_) | ValueConstraint::Direction(_) => {
            Some([false, false, true, false])
        },
        ValueConstraint::TripleTerm(_) => Some([false, false, false, true]),
        ValueConstraint::Stem(stem) => kinds(&ValueConstraint::NodeKind(stem.node_kind())),
        ValueConstraint::NodeKind(node_kind) => Some(match node_kind {
            NodeKind::Iri => [true, false, false, false],
            NodeKind::BNode => [false, true, false, false],
            NodeKind::Literal => [false, false, true, false],
            NodeKind::NonLiteral => [true, true, false, false],
            NodeKind::BNodeOrLiteral => [false, true, true, false],
            NodeKind::IriOrLiteral => [true, false, true, false],
            NodeKind::TripleTerm => [false, false, false, true],
        }),
        _ => None,
    }
}

fn rejects(constraint: &ValueConstraint, value: &Value) -> bool {
    match (constraint, value) {
        // A literal can have a lexical form that its datatype does not have, but it does not matter
        (ValueConstraint::Datatype(datatype), Value::Literal(literal)) => datatype != literal.datatype(),
        (ValueConstraint::Stem(stem), value) => !stem.accepts(value),
        (ValueConstraint::Language(lang), Value::Literal(literal)) => literal.lang() != Some(lang),
        (ValueConstraint::Direction(direction), Value::Literal(literal)) => literal.direction() != Some(*direction),
        _ => kinds(constraint).is_some_and(|[iri, _, literal, triple_term]| match value {
            Value::Iri(_) => !iri,
            Value::Literal(_) => !literal,
            Value::TripleTerm(_) => !triple_term,
        }),
    }
}

/// True if some counts of the values of a path are the ones that [`translate`] gives for the
/// repeated properties `qualified`, if no value satisfies two of them.
pub(crate) fn are_repeated_properties(all: &Property, qualified: &[Property]) -> bool {
    let values: BTreeSet<_> = qualified.iter().map(Property::value).collect();
    let disjoint = values.len() == qualified.len()
        && qualified
            .iter()
            .enumerate()
            .all(|(i, a)| qualified[i + 1..].iter().all(|b| are_disjoint(a.value(), b.value())));
    if qualified.len() < 2 || !disjoint {
        return false;
    }
    let cardinalities = || qualified.iter().map(|p| p.cardinality());
    let total = cardinalities().fold(Cardinality::new(0, Some(0)), Cardinality::plus);
    let exact = cardinalities().all(|c| c.max() == Some(c.min()));
    let any_of = ValueConstraint::or(qualified.iter().map(|p| p.value().clone()));
    all.cardinality() == total && (*all.value() == any_of || (exact && all.value().is_any()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CoShaMo, Literal};
    use rudof_iri::IriS;

    /// The values of the data: `(path, value)`.
    type Triples = Vec<(Path, Value)>;

    fn satisfies(value: &Value, constraint: &ValueConstraint) -> bool {
        match constraint {
            ValueConstraint::Any => true,
            ValueConstraint::Values(values) => values.contains(value),
            ValueConstraint::And(constraints) => constraints.iter().all(|c| satisfies(value, c)),
            ValueConstraint::Or(constraints) => constraints.iter().any(|c| satisfies(value, c)),
            ValueConstraint::Not(constraint) => !satisfies(value, constraint),
            other => panic!("unexpected {other}"),
        }
    }

    fn within(n: usize, cardinality: Cardinality) -> bool {
        cardinality.includes(Cardinality::new(n as u32, Some(n as u32)))
    }

    /// The definition of ShEx: it tries all the ways to share out the triples.
    fn matches(expression: &TripleExpr, triples: &Triples) -> bool {
        match expression {
            TripleExpr::Property(path, property) => {
                within(triples.len(), property.cardinality())
                    && triples.iter().all(|(p, v)| p == path && satisfies(v, property.value()))
            },
            TripleExpr::EachOf(members, cardinality) => {
                repeats(&|triples| matches_each(members, triples), triples, *cardinality)
            },
            TripleExpr::OneOf(members, cardinality) => repeats(
                &|triples| members.iter().any(|e| matches(e, triples)),
                triples,
                *cardinality,
            ),
        }
    }

    fn matches_each(members: &[TripleExpr], triples: &Triples) -> bool {
        match members.split_first() {
            None => triples.is_empty(),
            Some((first, rest)) => splits(triples)
                .into_iter()
                .any(|(a, b)| matches(first, &a) && matches_each(rest, &b)),
        }
    }

    fn repeats(once: &dyn Fn(&Triples) -> bool, triples: &Triples, cardinality: Cardinality) -> bool {
        if triples.is_empty() {
            return cardinality.min() == 0 || (once(triples) && cardinality.max() != Some(0));
        }
        if cardinality.max() == Some(0) {
            return false;
        }
        let rest = Cardinality::new(
            cardinality.min().saturating_sub(1),
            cardinality.max().map(|max| max - 1),
        );
        // Each repetition has a triple, or it only counts for the minimum
        splits(triples)
            .into_iter()
            .any(|(a, b)| (!a.is_empty() || (cardinality.min() > 0)) && once(&a) && repeats(once, &b, rest))
    }

    fn splits(triples: &Triples) -> Vec<(Triples, Triples)> {
        (0..1usize << triples.len())
            .map(|bits| {
                let indexed = triples.iter().cloned().enumerate();
                let (a, b): (Vec<_>, Vec<_>) = indexed.partition(|(i, _)| bits & (1 << i) != 0);
                let triples = |part: Vec<(usize, _)>| part.into_iter().map(|(_, t)| t).collect();
                (triples(a), triples(b))
            })
            .collect()
    }

    fn holds(alternatives: &[Vec<Count>], triples: &Triples) -> bool {
        alternatives.iter().any(|counts| {
            counts.iter().all(|count| {
                let (Count::All(_, property) | Count::Qualified(_, property)) = count;
                let values = triples.iter().filter(|(p, _)| p == count.path()).map(|(_, v)| v);
                let (yes, no): (Vec<_>, Vec<_>) = values.partition(|v| satisfies(v, property.value()));
                let is_valid = no.is_empty() || matches!(count, Count::Qualified(..));
                is_valid && within(yes.len(), property.cardinality())
            })
        })
    }

    /// Pseudorandom numbers, always the same.
    struct Numbers(u64);

    impl Numbers {
        fn below(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }

        fn cardinality(&mut self) -> Cardinality {
            const ALL: [&str; 10] = ["1", "1", "1", "0..1", "0..*", "1..*", "2", "1..2", "2..*", "2..3"];
            ALL[self.below(ALL.len() as u64) as usize].parse().unwrap()
        }

        fn expression(&mut self, depth: u32) -> TripleExpr {
            if depth == 0 || self.below(3) == 0 {
                let set = self.below(8);
                let values = (0..3).filter(|i| set & (1 << i) != 0).map(value).collect();
                let value = if set == 7 {
                    ValueConstraint::Any
                } else {
                    ValueConstraint::Values(values)
                };
                return TripleExpr::Property(path(self.below(4) / 3), Property::new(value, self.cardinality()));
            }
            let members: Vec<_> = (0..2 + self.below(2)).map(|_| self.expression(depth - 1)).collect();
            let cardinality = self.cardinality();
            // Not each_of and one_of, to check that they do not change the meaning
            if self.below(3) == 0 {
                TripleExpr::OneOf(members, cardinality)
            } else {
                TripleExpr::EachOf(members, cardinality)
            }
        }
    }

    fn value(i: u64) -> Value {
        Value::Literal(Literal::string(i.to_string()))
    }

    fn path(i: u64) -> Path {
        IriS::new_unchecked(&format!("http://example.org/p{i}")).into()
    }

    /// All the bags of at most 3 triples with two paths and three values.
    fn all_data() -> Vec<Triples> {
        let triples: Vec<_> = (0..4).map(|i| (path(i / 3), value(i % 3))).collect();
        let mut data: Vec<Vec<usize>> = vec![Vec::new()];
        let mut start = 0;
        for _ in 0..3 {
            let end = data.len();
            for i in start..end {
                for next in data[i].last().copied().unwrap_or(0)..triples.len() {
                    let mut bag = data[i].clone();
                    bag.push(next);
                    data.push(bag);
                }
            }
            start = end;
        }
        let to_triples = |bag: Vec<usize>| bag.into_iter().map(|i| triples[i].clone()).collect();
        data.into_iter().map(to_triples).collect()
    }

    #[test]
    fn the_translation_has_the_semantics_of_shex() {
        let data = all_data();
        let mut numbers = Numbers(42);
        let mut translated = 0;
        for _ in 0..1000 {
            let expression = numbers.expression(2);
            let simplified = expression.clone().simplify();
            let translation = translate(&expression);
            translated += usize::from(translation.is_ok());
            // An expression only sees the triples with its paths
            let paths = expression.paths();
            let is_visible = |triples: &&Triples| triples.iter().all(|(p, _)| paths.contains(p));
            for triples in data.iter().filter(is_visible) {
                let expected = matches(&expression, triples);
                assert_eq!(
                    matches(&simplified, triples),
                    expected,
                    "{expression} as {simplified} for {triples:?}"
                );
                if let Ok(alternatives) = &translation {
                    let holds = holds(alternatives, triples);
                    assert_eq!(holds, expected, "{expression} as {alternatives:?} for {triples:?}");
                }
            }
        }
        assert!(translated > 300, "only {translated} translations");
    }

    #[test]
    fn extra_has_the_semantics_of_shex() {
        let data = all_data();
        let mut numbers = Numbers(42);
        let mut translated = 0;
        for _ in 0..300 {
            let expression = numbers.expression(2);
            let extra = expression.clone().with_extra(path(0));
            let translation = translate(&extra);
            translated += usize::from(translation.is_ok());
            let (properties, paths) = (expression.properties(), extra.paths());
            for triples in data.iter().filter(|t| t.iter().all(|(p, _)| paths.contains(p))) {
                let matches_property = |p: &Path, v: &Value| {
                    properties
                        .iter()
                        .any(|(q, property)| *q == p && satisfies(v, property.value()))
                };
                let is_extra = |p: &Path, v: &Value| *p == path(0) && !matches_property(p, v);
                let rest = triples.iter().filter(|(p, v)| !is_extra(p, v)).cloned().collect();
                let expected = matches(&expression, &rest);
                assert_eq!(
                    matches(&extra, triples),
                    expected,
                    "{expression} as {extra} for {triples:?}"
                );
                if let Ok(alternatives) = &translation {
                    let holds = holds(alternatives, triples);
                    assert_eq!(holds, expected, "{extra} as {alternatives:?} for {triples:?}");
                }
            }
        }
        assert!(translated > 100, "only {translated} translations");
    }

    fn expression(yaml: &str) -> TripleExpr {
        let yaml = format!("prefixes: {{ ex: http://e.org/ }}\nshapes: {{ _:s: {{ expressions: [{yaml}] }} }}");
        let coshamo = CoShaMo::from_yaml(&yaml).unwrap();
        coshamo.shapes()[0].expressions().first().unwrap().clone()
    }

    #[test]
    fn some_groups_have_no_translation() {
        for (yaml, reason) in [
            ("{ ex:p: {}, ex:q: {}, card: 0..* }", "depend on each other"),
            ("{ ex:p: {}, ex:q: { card: 1..* }, card: 1..* }", "depend on each other"),
            (
                "{ eachOf: [{ ex:p: { nodeKind: IRI } }, { ex:p: { nodeKind: Literal } }], card: 2..* }",
                "depend on each other",
            ),
            (
                "{ eachOf: [{ ex:p: { card: 2 } }], card: 0..* }",
                "multiple of another number",
            ),
            (
                "{ oneOf: [{ ex:p: { card: 2 } }, { ex:q: {} }], card: 0..* }",
                "multiple of another number",
            ),
            ("{ ex:p: {}, ex:q: {}, card: 0..100 }", "too many combinations"),
        ] {
            let error = translate(&expression(yaml)).unwrap_err();
            assert!(error.contains(reason), "{yaml}: {error}");
        }
        // These groups are repeated too, but the numbers of values do not depend on each other
        for yaml in [
            "{ ex:p: {}, ex:q: { card: 0..* }, card: 1..* }",
            "{ ex:p: {}, ex:q: {}, card: 0..1 }",
            "{ ex:p: {}, ex:q: {}, card: 2..3 }",
            "{ oneOf: [{ ex:p: {} }, { ex:q: {} }], card: 1..* }",
        ] {
            assert!(translate(&expression(yaml)).is_ok(), "{yaml}");
        }
    }
}

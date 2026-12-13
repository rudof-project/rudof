//! An indexed set of triples: the evaluation graph.

use crate::term::{Term, Triple};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Default)]
pub(crate) struct Graph {
    triples: Vec<Triple>,
    set: HashSet<Triple>,
    by_s: HashMap<Term, Vec<usize>>,
    by_p: HashMap<Term, Vec<usize>>,
    by_o: HashMap<Term, Vec<usize>>,
}

impl Graph {
    pub fn contains(&self, t: &Triple) -> bool {
        self.set.contains(t)
    }

    /// Adds a triple. Returns `false` if it was already in the graph.
    pub fn insert(&mut self, t: Triple) -> bool {
        if self.set.contains(&t) {
            return false;
        }
        let n = self.triples.len();
        self.by_s.entry(t.subject.clone()).or_default().push(n);
        self.by_p.entry(t.predicate.clone()).or_default().push(n);
        self.by_o.entry(t.object.clone()).or_default().push(n);
        self.set.insert(t.clone());
        self.triples.push(t);
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = &Triple> {
        self.triples.iter()
    }

    /// The triples that can match the given terms, `None` being any term.
    /// The result can have more triples than the exact matches.
    pub fn candidates<'a>(
        &'a self,
        s: Option<&Term>,
        p: Option<&Term>,
        o: Option<&Term>,
    ) -> Box<dyn Iterator<Item = &'a Triple> + 'a> {
        let lists = [
            s.map(|s| self.by_s.get(s)),
            p.map(|p| self.by_p.get(p)),
            o.map(|o| self.by_o.get(o)),
        ];
        let mut best: Option<&Vec<usize>> = None;
        for list in lists.into_iter().flatten() {
            match list {
                None => return Box::new(std::iter::empty()),
                Some(l) if best.is_none_or(|b| l.len() < b.len()) => best = Some(l),
                Some(_) => {},
            }
        }
        match best {
            Some(list) => Box::new(list.iter().map(|n| &self.triples[*n])),
            None => Box::new(self.triples.iter()),
        }
    }
}

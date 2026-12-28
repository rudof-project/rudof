use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};
use std::hash::{Hash, Hasher};

/// A set that remembers the order in which its elements were added.
///
/// The order is only for the readers of a schema. Two sets with the same elements are equal.
#[derive(Clone)]
pub struct OrderedSet<T> {
    /// The elements and their positions.
    positions: BTreeMap<T, usize>,
    next: usize,
}

impl<T: Ord> OrderedSet<T> {
    pub fn new() -> Self {
        OrderedSet {
            positions: BTreeMap::new(),
            next: 0,
        }
    }

    /// Adds an element at the end. An element that is already in the set keeps its position.
    pub fn insert(&mut self, element: T) -> bool {
        if self.positions.contains_key(&element) {
            return false;
        }
        self.positions.insert(element, self.next);
        self.next += 1;
        true
    }

    pub fn remove(&mut self, element: &T) -> bool {
        self.positions.remove(element).is_some()
    }

    pub fn retain(&mut self, mut condition: impl FnMut(&T) -> bool) {
        self.positions.retain(|element, _| condition(element));
    }

    pub fn contains(&self, element: &T) -> bool {
        self.positions.contains_key(element)
    }

    pub fn is_subset(&self, other: &Self) -> bool {
        self.positions.keys().all(|element| other.contains(element))
    }

    pub fn is_disjoint(&self, other: &Self) -> bool {
        !self.positions.keys().any(|element| other.contains(element))
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The elements in the order in which they were added.
    pub fn iter(&self) -> std::vec::IntoIter<&T> {
        let mut elements: Vec<_> = self.positions.iter().collect();
        elements.sort_unstable_by_key(|(_, position)| **position);
        let elements: Vec<_> = elements.into_iter().map(|(element, _)| element).collect();
        elements.into_iter()
    }

    pub fn first(&self) -> Option<&T> {
        let first = self.positions.iter().min_by_key(|(_, position)| **position);
        first.map(|(element, _)| element)
    }
}

impl<T: Ord> Default for OrderedSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Ord> PartialEq for OrderedSet<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T: Ord> Eq for OrderedSet<T> {}

impl<T: Ord> PartialOrd for OrderedSet<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: Ord> Ord for OrderedSet<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.positions.keys().cmp(other.positions.keys())
    }
}

impl<T: Hash> Hash for OrderedSet<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.positions.len().hash(state);
        self.positions.keys().for_each(|element| element.hash(state));
    }
}

impl<T: Ord + Debug> Debug for OrderedSet<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self).finish()
    }
}

impl<T: Ord> Extend<T> for OrderedSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, elements: I) {
        for element in elements {
            self.insert(element);
        }
    }
}

impl<T: Ord> FromIterator<T> for OrderedSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(elements: I) -> Self {
        let mut set = Self::new();
        set.extend(elements);
        set
    }
}

impl<T: Ord, const N: usize> From<[T; N]> for OrderedSet<T> {
    fn from(elements: [T; N]) -> Self {
        elements.into_iter().collect()
    }
}

impl<T> IntoIterator for OrderedSet<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        let mut elements: Vec<_> = self.positions.into_iter().collect();
        elements.sort_unstable_by_key(|(_, position)| *position);
        let elements: Vec<_> = elements.into_iter().map(|(element, _)| element).collect();
        elements.into_iter()
    }
}

impl<'a, T: Ord> IntoIterator for &'a OrderedSet<T> {
    type Item = &'a T;
    type IntoIter = std::vec::IntoIter<&'a T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T: Ord + Serialize> Serialize for OrderedSet<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self)
    }
}

impl<'de, T: Ord + Deserialize<'de>> Deserialize<'de> for OrderedSet<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Vec::deserialize(deserializer)?.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_is_kept_but_it_does_not_matter() {
        let mut set = OrderedSet::from([3, 1, 2]);
        assert!(!set.insert(3) && set.insert(0));
        assert_eq!(set.iter().copied().collect::<Vec<_>>(), [3, 1, 2, 0]);
        assert_eq!(set.first(), Some(&3));
        assert_eq!(set, OrderedSet::from([0, 1, 2, 3]));
        assert!(OrderedSet::from([2, 3]).is_subset(&set) && set > OrderedSet::from([0, 1]));
        set.remove(&3);
        assert_eq!(format!("{set:?}"), "{1, 2, 0}");
    }
}

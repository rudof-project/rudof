//! The blocks `{| ... |}` of a triple constraint: a partition of the reifiers of a triple.

use crate::{Node, ShapeLabelIdx};
use rbe::{Cardinality, Max};
use serde::{Deserialize, Serialize};
use std::fmt::Display;

/// A block `{| shape |} cardinality`. A block without a shape, `{| . |}`, accepts any reifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ReifierBlock {
    shape: Option<ShapeLabelIdx>,
    cardinality: Cardinality,
}

impl ReifierBlock {
    pub fn new(shape: Option<ShapeLabelIdx>, cardinality: Cardinality) -> Self {
        ReifierBlock { shape, cardinality }
    }

    pub fn shape(&self) -> Option<ShapeLabelIdx> {
        self.shape
    }

    pub fn cardinality(&self) -> &Cardinality {
        &self.cardinality
    }

    /// Whether the block accepts a reifier that conforms to `shapes`.
    fn accepts(&self, shapes: &[ShapeLabelIdx]) -> bool {
        self.shape.is_none_or(|shape| shapes.contains(&shape))
    }

    fn min(&self) -> usize {
        self.cardinality.min.value
    }

    fn max(&self) -> usize {
        match self.cardinality.max {
            Max::Unbounded => usize::MAX,
            Max::IntMax(max) => max,
        }
    }
}

impl Display for ReifierBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.shape {
            Some(shape) => write!(f, "{{| @{shape} |}}{}", self.cardinality),
            None => write!(f, "{{| . |}}{}", self.cardinality),
        }
    }
}

/// Puts each reifier in one block, such that the cardinality of all the blocks is met. Returns
/// the block of each reifier, or `None` if there is no such partition.
///
/// `reifiers` has each reifier with the shapes that it conforms to.
///
/// It is a bipartite matching with a lower and an upper bound for each block. First it fills the
/// blocks up to their minimum, and then it places the other reifiers. The second step can move a
/// reifier to a different block, but it never takes one from a block without a replacement. So the
/// minimums stay met.
pub fn assign(blocks: &[ReifierBlock], reifiers: &[(Node, Vec<ShapeLabelIdx>)]) -> Option<Vec<usize>> {
    let mut required = 0_usize;
    for block in blocks {
        required = required.saturating_add(block.min());
    }
    if required > reifiers.len() {
        return None;
    }
    let mut matching = Matching {
        blocks,
        reifiers,
        block_of: vec![None; reifiers.len()],
    };
    let mins: Vec<usize> = blocks.iter().map(ReifierBlock::min).collect();
    let placed = (0..reifiers.len())
        .filter(|r| matching.place(*r, &mins, &mut vec![false; blocks.len()]))
        .count();
    if placed < required {
        return None;
    }
    let maxs: Vec<usize> = blocks.iter().map(ReifierBlock::max).collect();
    for r in 0..reifiers.len() {
        if matching.block_of[r].is_none() && !matching.place(r, &maxs, &mut vec![false; blocks.len()]) {
            return None;
        }
    }
    matching.block_of.into_iter().collect()
}

/// Why the reifiers of a triple do not match the blocks.
pub(crate) fn explain(blocks: &[ReifierBlock], reifiers: &[(Node, Vec<ShapeLabelIdx>)]) -> String {
    if reifiers.is_empty() {
        return "the triple has no reifiers".to_owned();
    }
    let misfit = reifiers
        .iter()
        .find(|(_, shapes)| !blocks.iter().any(|block| block.accepts(shapes)));
    if let Some((reifier, _)) = misfit {
        return format!("the reifier {reifier} does not conform to the shape of any reifier block");
    }
    let shown: Vec<String> = reifiers.iter().map(|(reifier, _)| reifier.to_string()).collect();
    format!(
        "the reifiers {} do not agree with the cardinalities of the reifier blocks",
        shown.join(", ")
    )
}

struct Matching<'a> {
    blocks: &'a [ReifierBlock],
    reifiers: &'a [(Node, Vec<ShapeLabelIdx>)],
    block_of: Vec<Option<usize>>,
}

impl Matching<'_> {
    /// Finds a block for the reifier `r`, and moves other reifiers if it is necessary.
    /// `capacity` has the number of reifiers that each block can have.
    fn place(&mut self, r: usize, capacity: &[usize], visited: &mut [bool]) -> bool {
        for b in 0..self.blocks.len() {
            if visited[b] || !self.blocks[b].accepts(&self.reifiers[r].1) {
                continue;
            }
            visited[b] = true;
            let members: Vec<usize> = (0..self.block_of.len())
                .filter(|m| self.block_of[*m] == Some(b))
                .collect();
            if members.len() < capacity[b] || members.into_iter().any(|m| self.place(m, capacity, visited)) {
                self.block_of[r] = Some(b);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbe::Min;
    use rudof_iri::IriS;

    fn shape(n: usize) -> ShapeLabelIdx {
        ShapeLabelIdx::from(n)
    }

    fn block(shape: Option<usize>, min: usize, max: Option<usize>) -> ReifierBlock {
        let max = max.map_or(Max::Unbounded, Max::IntMax);
        ReifierBlock::new(
            shape.map(ShapeLabelIdx::from),
            Cardinality::from(Min { value: min }, max),
        )
    }

    /// One reifier for each list of shapes
    fn reifiers(shapes: &[&[usize]]) -> Vec<(Node, Vec<ShapeLabelIdx>)> {
        shapes
            .iter()
            .enumerate()
            .map(|(n, shapes)| {
                let node = Node::iri(IriS::new_unchecked(&format!("http://example.org/r{n}")));
                (node, shapes.iter().map(|s| shape(*s)).collect())
            })
            .collect()
    }

    #[test]
    fn no_blocks_accept_no_reifiers() {
        assert_eq!(assign(&[], &[]), Some(vec![]));
        assert_eq!(assign(&[], &reifiers(&[&[]])), None);
    }

    #[test]
    fn all_the_reifiers_must_be_in_a_block() {
        let blocks = [block(Some(1), 0, None)];
        assert_eq!(assign(&blocks, &reifiers(&[&[1], &[1]])), Some(vec![0, 0]));
        assert_eq!(assign(&blocks, &reifiers(&[&[1], &[2]])), None);
    }

    #[test]
    fn the_cardinalities_are_met() {
        let blocks = [block(None, 1, Some(2))];
        assert_eq!(assign(&blocks, &[]), None);
        assert!(assign(&blocks, &reifiers(&[&[], &[]])).is_some());
        assert_eq!(assign(&blocks, &reifiers(&[&[], &[], &[]])), None);
    }

    #[test]
    fn a_reifier_moves_when_another_one_needs_its_block() {
        // The first reifier fits in the two blocks, and the second one only in the first block
        let blocks = [block(Some(1), 1, Some(1)), block(Some(2), 1, Some(1))];
        assert_eq!(assign(&blocks, &reifiers(&[&[1, 2], &[1]])), Some(vec![1, 0]));
    }

    #[test]
    fn a_minimum_is_met_before_the_other_reifiers_are_placed() {
        // A greedy choice puts the reifiers in the first block, and leaves the second one empty
        let blocks = [block(None, 0, None), block(Some(1), 1, Some(1))];
        assert_eq!(assign(&blocks, &reifiers(&[&[1], &[]])), Some(vec![1, 0]));
        assert_eq!(assign(&blocks, &reifiers(&[&[], &[]])), None);
    }

    /// The matching finds a partition when, and only when, the search of all of them finds one.
    #[test]
    fn same_result_as_trying_all_the_partitions() {
        let options = [
            block(Some(0), 1, Some(1)),
            block(Some(1), 0, Some(2)),
            block(None, 1, None),
        ];
        let kinds: [&[usize]; 4] = [&[], &[0], &[1], &[0, 1]];
        for n_blocks in 0..=2_u32 {
            for choice in 0..options.len().pow(n_blocks) {
                let blocks: Vec<ReifierBlock> = digits(choice, options.len(), n_blocks)
                    .map(|d| options[d].clone())
                    .collect();
                for n in 0..=3_u32 {
                    for code in 0..kinds.len().pow(n) {
                        let shapes: Vec<&[usize]> = digits(code, kinds.len(), n).map(|d| kinds[d]).collect();
                        let reifiers = reifiers(&shapes);
                        let expected = (0..blocks.len().pow(n)).any(|partition| {
                            let of: Vec<usize> = digits(partition, blocks.len(), n).collect();
                            is_partition(&blocks, &reifiers, &of)
                        });
                        let found = assign(&blocks, &reifiers);
                        assert_eq!(found.is_some(), expected, "{blocks:?} {shapes:?}");
                        assert!(found.is_none_or(|of| is_partition(&blocks, &reifiers, &of)));
                    }
                }
            }
        }
    }

    fn digits(mut n: usize, base: usize, len: u32) -> impl Iterator<Item = usize> {
        (0..len).map(move |_| {
            let digit = n % base;
            n /= base;
            digit
        })
    }

    fn is_partition(blocks: &[ReifierBlock], reifiers: &[(Node, Vec<ShapeLabelIdx>)], of: &[usize]) -> bool {
        of.iter()
            .zip(reifiers)
            .all(|(b, (_, shapes))| blocks[*b].accepts(shapes))
            && blocks.iter().enumerate().all(|(b, block)| {
                let size = of.iter().filter(|x| **x == b).count();
                block.min() <= size && size <= block.max()
            })
    }
}

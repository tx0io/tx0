//! States that keep a few sets of facts apart, one for each group of paths, instead of only
//! the facts that hold on all paths.
//!
//! A [`Disjunctive`] state is a list of at most `MAX` disjuncts, [`MAX_DISJUNCTS`] by default, each a
//! [`Conjunction`] of facts that hold together on some paths. Joining two states keeps the
//! disjuncts of both, drops those another one covers, and merges the last two in their order
//! while there are too many, keeping only the facts both have. Widening merges all into one.
//! None of this depends on what the facts are, so analyses with different facts share it.

use crate::solver::Lattice;

/// The most disjuncts a state keeps.
pub const MAX_DISJUNCTS: usize = 4;

/// The facts that hold together on some paths: one disjunct of a [`Disjunctive`] state.
pub trait Conjunction: Clone + Ord + Default {
    /// The facts both conjunctions have.
    #[must_use]
    fn common(&self, other: &Self) -> Self;

    /// Whether every fact of `self` is in `other`, so that `self` covers more paths.
    fn subsumes(&self, other: &Self) -> bool;

    /// How many facts the conjunction holds, for the weight of a state (see
    /// [`Lattice::weight`]).
    fn size(&self) -> usize {
        1
    }
}

/// Facts that count as one unit of work in the weight of a disjunctive state.
const FACTS_PER_UNIT: usize = 4;

/// The disjuncts at a point, at most `MAX`; none means the point is not reached.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Disjunctive<D, const MAX: usize = MAX_DISJUNCTS> {
    /// Sorted and without one that another covers, after [`Disjunctive::normalize`].
    pub disjuncts: Vec<D>,
}

impl<D, const MAX: usize> Default for Disjunctive<D, MAX> {
    fn default() -> Self {
        Self { disjuncts: Vec::new() }
    }
}

impl<D: Conjunction, const MAX: usize> Disjunctive<D, MAX> {
    /// The state at the start, where nothing is known yet.
    #[must_use]
    pub fn start() -> Self {
        Self { disjuncts: vec![D::default()] }
    }

    /// A state of these disjuncts, normalized.
    #[must_use]
    pub fn of(disjuncts: Vec<D>) -> Self {
        let mut s = Self { disjuncts };
        s.normalize();
        s
    }

    /// Takes the disjuncts out, leaving the state unreached.
    pub fn take(&mut self) -> Vec<D> {
        std::mem::take(&mut self.disjuncts)
    }

    #[must_use]
    pub fn disjuncts(&self) -> &[D] {
        &self.disjuncts
    }

    #[must_use]
    pub fn is_reached(&self) -> bool {
        !self.disjuncts.is_empty()
    }

    /// Sorts, removes disjuncts covered by others, and merges down to the limit.
    pub fn normalize(&mut self) {
        let d = &mut self.disjuncts;
        d.sort();
        d.dedup();
        let mut i = 0;
        while i < d.len() {
            if (0..d.len()).any(|j| j != i && d[j].subsumes(&d[i])) {
                d.remove(i);
            } else {
                i += 1;
            }
        }
        if d.len() > MAX {
            let last = d.pop().unwrap_or_default();
            let merged = d.pop().unwrap_or_default().common(&last);
            d.push(merged);
            self.normalize();
        }
    }
}

impl<D: Conjunction, const MAX: usize> Lattice for Disjunctive<D, MAX> {
    fn join(&mut self, other: &Self) -> bool {
        let before = self.clone();
        self.disjuncts.extend(other.disjuncts.iter().cloned());
        self.normalize();
        *self != before
    }

    fn widen(&mut self, other: &Self) -> bool {
        let before = self.clone();
        let mut all = self.disjuncts.iter().chain(&other.disjuncts);
        if let Some(first) = all.next() {
            let merged = all.fold(first.clone(), |acc, d| acc.common(d));
            self.disjuncts = vec![merged];
        }
        *self != before
    }

    /// One unit, and one more for each [`FACTS_PER_UNIT`] facts over all disjuncts: joining
    /// and normalizing them costs in proportion to their facts.
    fn weight(&self) -> u32 {
        let facts: usize = self.disjuncts.iter().map(Conjunction::size).sum();
        u32::try_from(1 + facts / FACTS_PER_UNIT).unwrap_or(u32::MAX)
    }
}

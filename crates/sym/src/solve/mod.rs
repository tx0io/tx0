//! The SMT-light solver: conjunctions of boolean terms, decided incrementally.
//!
//! Atoms are boolean terms of a [`Terms`] arena. [`Solver::push`] adds one and opens a
//! scope, [`Solver::pop`] removes the last one, and [`Solver::check`] decides the
//! conjunction of the atoms on the stack within a step budget:
//!
//! - [`Check::Unsat`]: the atoms contradict each other; proven.
//! - [`Check::Sat`]: a model was found and checked by evaluating every atom on it; the
//!   model is returned.
//! - [`Check::Unknown`]: the budget ran out or the theories could not decide. A path with
//!   an unknown condition is kept; a finding never rests on `Unknown`.
//!
//! The theories cooperate on one e-graph of the terms the atoms mention:
//!
//! - equality with uninterpreted functions by union-find and congruence closure
//!   (Nieuwenhuis and Oliveras 2007), and disequalities;
//! - per equivalence class, unsigned and signed intervals, a congruence `x ≡ r (mod m)`
//!   (Granger 1989) and known bits (the tristate numbers of Vishwanathan et al. 2022), all
//!   of a machine width with wraparound, refined against each other and propagated through
//!   the operations of the terms in both directions;
//! - difference constraints `x - y <= c` between terms, in the signed and the unsigned
//!   reading, with a negative-cycle check on each new edge (Cotton and Maler 2006) and
//!   bounds propagated along the edges;
//! - booleans by propagation through `Not`, `And`, `Or`, and case splits on disjunctions
//!   that propagation leaves open.
//!
//! State is kept on a trail, so `pop` undoes exactly what the popped atoms added.

mod dom;
mod engine;
mod model;
pub mod smtlib;

use crate::term::{TermId, Terms};

/// A boolean term asserted to be true.
pub type Atom = TermId;

/// A step limit for one query. One step is one merge, one propagation of a term, one edge
/// relaxation or one evaluation while checking a model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Budget {
    pub steps: u32,
}

impl Budget {
    /// The per-query budget of the design, 2 000 steps.
    pub const QUERY: Self = Self { steps: 2_000 };

    #[must_use]
    pub const fn new(steps: u32) -> Self {
        Self { steps }
    }
}

/// The answer to a query.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Check {
    /// Satisfiable; with a checked model when one was found cheaply.
    Sat(Option<Model>),
    Unsat,
    Unknown,
}

impl Check {
    #[must_use]
    pub const fn is_unsat(&self) -> bool {
        matches!(self, Self::Unsat)
    }

    /// Whether the path must be kept: `Sat` or `Unknown`.
    #[must_use]
    pub const fn may_be_sat(&self) -> bool {
        !self.is_unsat()
    }
}

/// Values of the terms of a satisfying assignment, zero-extended to 64 bits.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Model {
    /// Sorted by term.
    values: Vec<(TermId, u64)>,
}

impl Model {
    /// The value of a term the atoms mention (variables, applications, lengths and every
    /// subterm).
    #[must_use]
    pub fn value(&self, t: TermId) -> Option<u64> {
        self.values.binary_search_by_key(&t, |&(k, _)| k).ok().map(|i| self.values[i].1)
    }

    /// Every valued term, sorted by term.
    #[must_use]
    pub fn values(&self) -> &[(TermId, u64)] {
        &self.values
    }
}

/// An incremental solver for conjunctions of atoms over one [`Terms`] arena.
#[derive(Debug, Default)]
pub struct Solver {
    engine: engine::Engine,
}

impl Solver {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asserts `atom`, a boolean term, in a new scope. Work is deferred to the next check.
    pub fn push(&mut self, atom: Atom) {
        self.engine.push(atom);
    }

    /// Removes the most recently pushed atom and everything it implied.
    ///
    /// # Panics
    ///
    /// When no atom is on the stack.
    pub fn pop(&mut self) {
        self.engine.pop();
    }

    /// Number of atoms on the stack.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.engine.depth()
    }

    /// The atoms on the stack, oldest first.
    #[must_use]
    pub fn atoms(&self) -> &[Atom] {
        self.engine.atoms()
    }

    /// Decides the conjunction of the atoms on the stack within `budget`.
    pub fn check(&mut self, terms: &Terms, budget: Budget) -> Check {
        self.engine.check(terms, budget, true)
    }

    /// Tries only to refute the atoms on the stack: [`Check::Unsat`], or [`Check::Unknown`]
    /// without looking for a model. Cheaper than [`Solver::check`]; enough to prune a path
    /// and to prove that a condition holds (refute its negation).
    pub fn refute(&mut self, terms: &Terms, budget: Budget) -> Check {
        self.engine.check(terms, budget, false)
    }

    /// [`Solver::refute`] with `atom` added, leaving the stack as it was.
    pub fn refute_with(&mut self, terms: &Terms, atom: Atom, budget: Budget) -> Check {
        self.push(atom);
        let answer = self.refute(terms, budget);
        self.pop();
        answer
    }

    /// Decides the atoms on the stack together with `atom`, leaving the stack as it was.
    pub fn check_with(&mut self, terms: &Terms, atom: Atom, budget: Budget) -> Check {
        self.push(atom);
        let answer = self.check(terms, budget);
        self.pop();
        answer
    }

    /// Steps spent by the last check.
    #[must_use]
    pub fn last_steps(&self) -> u32 {
        self.engine.last_steps()
    }

    /// Steps spent by all checks since creation or the last clear.
    #[must_use]
    pub fn total_steps(&self) -> u64 {
        self.engine.total_steps()
    }

    /// Pops every atom and keeps the allocations, for the next function.
    pub fn clear(&mut self) {
        self.engine.clear();
    }

    /// Bytes reserved by the solver's tables.
    #[must_use]
    pub fn reserved_bytes(&self) -> usize {
        self.engine.reserved_bytes()
    }
}

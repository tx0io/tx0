//! The solver's state and its decision procedure.

use super::{Atom, Budget, Check};
use crate::term::Terms;

#[derive(Debug, Default)]
pub(super) struct Engine {
    atoms: Vec<Atom>,
    last_steps: u32,
    total_steps: u64,
}

impl Engine {
    pub(super) fn push(&mut self, atom: Atom) {
        self.atoms.push(atom);
    }

    pub(super) fn pop(&mut self) {
        self.atoms.pop().expect("pop needs an atom on the stack");
    }

    pub(super) fn depth(&self) -> usize {
        self.atoms.len()
    }

    pub(super) fn atoms(&self) -> &[Atom] {
        &self.atoms
    }

    pub(super) fn check(&mut self, _terms: &Terms, _budget: Budget) -> Check {
        self.last_steps = 0;
        Check::Unknown
    }

    pub(super) fn last_steps(&self) -> u32 {
        self.last_steps
    }

    pub(super) fn total_steps(&self) -> u64 {
        self.total_steps
    }

    pub(super) fn clear(&mut self) {
        self.atoms.clear();
    }

    pub(super) fn reserved_bytes(&self) -> usize {
        self.atoms.capacity() * size_of::<Atom>()
    }
}

//! The core of the symbolic layer: terms, persistent maps and a small solver.
//!
//! Everything here lives in per-function arenas and is addressed by `u32` ids, so a
//! function's analysis allocates a few growing vectors and nothing per term once they have
//! grown. Clearing an arena keeps its capacity for the next function.
//!
//! - [`Terms`] builds hash-consed terms over machine integers of a fixed width, booleans and
//!   references. Construction canonicalises (constant folding, sorted operands of
//!   commutative operations, linear sums, `x - x = 0`), so equal terms are equal ids and
//!   most equalities need no solver (Filliâtre and Conchon 2006).
//! - [`PMap`] is a persistent map from `u32` keys, a big-endian Patricia trie (Okasaki and
//!   Gill 1998) whose nodes are hash-consed in a [`Maps`] store. Forking a state copies one
//!   id; equal maps are equal ids, so joins of shared or equal parts cost nothing.
//! - [`solve::Solver`] decides conjunctions of boolean terms incrementally (`push`, `pop`,
//!   `check`) with congruence closure, intervals with congruences and wraparound, known bits
//!   and difference constraints. Every answer is `Sat` with a checked model, `Unsat`, or
//!   `Unknown` when the budget runs out or the theories cannot decide.
//!
//! No result depends on time: every limit is counted in steps.

#![allow(clippy::many_single_char_names)]

pub mod arena;
mod canon;
mod intern;
pub mod pmap;
pub mod solve;
pub mod term;

pub use arena::Arena;
pub use pmap::{Maps, PMap};
pub use term::{Op, Sort, TermId, Terms};

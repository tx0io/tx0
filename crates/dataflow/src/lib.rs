//! Dataflow analyses over the shared IR, and function summaries.
//!
//! [`solve`] is a worklist solver for analyses over the blocks of a [`Body`](tx0_ir::Body),
//! forward or backward. An analysis gives its facts as a [`Lattice`], and how blocks and
//! edges change them; edges see the arguments passed to block parameters and can drop
//! facts on paths whose condition cannot hold. The solver takes blocks in a fixed order,
//! widens after a fixed number of visits and stops after a fixed number of steps, so the
//! same body always gives the same facts, on any machine and under any load. A result
//! that hit the step limit says so and must be treated as unknown.
//!
//! The analyses so far are intraprocedural:
//!
//! - [`constants`]: constant values and sets of up to eight strings, sparse over SSA
//!   values and conditional on which edges can be taken;
//! - [`liveness`] and [`needed_values`]: which values are still needed at block
//!   boundaries, and which are never needed at all;
//! - [`maybe_undefined`] and [`undefined_reads`]: reads that may come before any
//!   assignment;
//! - [`nullness`]: whether values can be null, keeping up to four paths apart, with the
//!   dereferences of values that are null on some or every path; [`may_dereference_null`]
//!   tells in one pass whether there can be any.
//!
//! [`summarize`] turns the facts about a body into a [`Summary`] of what callers can
//! observe: the constants, nullness and parameter identity of each result, and how
//! complete that is. Summaries are free of positions, have a fixed binary encoding and a
//! fingerprint. Using the summaries of callees at call sites, and scheduling bodies by
//! the strongly connected components of the call graph, is the next step; until then
//! every call result is unknown.

mod constants;
mod definite;
mod disjunctive;
mod graph;
mod liveness;
mod nullness;
mod solver;
mod summary;

pub use constants::{Constants, MAX_STRINGS, Value, constants};
pub use definite::{UndefinedRead, maybe_undefined, undefined_reads};
pub use disjunctive::{Conjunction, Disjunctive, MAX_DISJUNCTS};
pub use liveness::{BitSet, Liveness, liveness, needed_values};
pub use nullness::{
    Disjunct, Fact, NullAnalysis, NullDeref, NullRules, NullState, Nullness, Nullnesses, Truth, assume,
    assume_null, defined, fact, may_dereference_null, nullness, pass_arguments, take_edge,
};
pub use solver::{Analysis, Direction, Lattice, Limits, Results, solve, solve_in_order};
pub use summary::{Completeness, ReturnFact, SUMMARY_DOMAIN, SUMMARY_VERSION, Summary, summarize};

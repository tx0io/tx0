//! Checks across calls: values that reach a division or an index, and memory that callees
//! free or allocate.
//!
//! The checks follow the design of per-function summaries with latent issues: a function
//! is described once, in terms of its parameters and of what its callees do, and a caller
//! puts its own arguments in to see whether an issue of the callee happens on its call. A
//! finding needs evidence on the caller's side, such as a constant, the length of the very
//! array it passes, or a pointer it uses after the callee freed it; a condition that is
//! merely possible is never reported.
//!
//! The work is split over the two phases of a check, as taint analysis is:
//!
//! 1. While a file is checked, the language pack lowers each function and writes a
//!    [`Record`] into the file's summary through a [`Draft`]: [`values::analyze`] for
//!    integers, and the pack's own path analysis for memory (C).
//! 2. A [`DeepRule`] per kind of finding composes the records of the checked file with
//!    those of the functions its calls reach, through the project view, with [`Eval`].
//!
//! [`domain`] gives the same analysis as a `tx0-interproc` domain over `tx0-summary`
//! summaries, for the scheduler of the deep engine.

pub mod domain;
pub mod draft;
pub mod eval;
pub mod record;
pub mod rule;
pub mod values;

pub use draft::{Draft, add_records};
pub use eval::{Env, Eval, Fid, Found};
pub use record::{Arg, Cond, EventKind, Fact, Need, Record};
pub use rule::DeepRule;

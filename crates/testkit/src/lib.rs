//! Test support: generated cases with shrinking, golden files and temporary directories.
//!
//! A generated test is a plain `#[test]` function that calls [`check`] with a property.
//! The property draws its input from a [`Gen`] and panics when it does not hold:
//!
//! ```
//! use tx0_testkit::check;
//!
//! check("reverse_twice", 100, |g| {
//!     let items = g.draw(|g| g.vec(0..=20, |g| g.int::<u32>()));
//!     let mut twice = items.clone();
//!     twice.reverse();
//!     twice.reverse();
//!     assert_eq!(twice, items);
//! });
//! ```
//!
//! Every case is driven by a seed, and every choice a generator makes is recorded. A
//! failing case is shrunk by simplifying the recorded choices and reported with its seed
//! and its minimal choices, either of which replays it. The environment controls a run:
//!
//! - `TX0_CASES=<n>` sets the number of cases of every generated test, so the same tests
//!   run briefly on every commit and for hours on the nightly runners.
//! - `TX0_SEED=<seed>` runs only the case with this seed.
//! - `TX0_REPLAY=<choices>` runs only the given choices, without shrinking.
//! - `TX0_UPDATE_SNAPSHOTS=1` makes [`snapshot`] rewrite golden files.
//!
//! [`Rng`] and [`for_each_seed`] are the plain seeded randomness underneath, for tests that
//! do not need shrinking.

mod check;
mod generate;
mod rng;
mod shrink;
mod snapshot;
mod temp;

pub use check::{Config, Failure, cases, cases_heavy, check, find_failure, for_each_seed};
pub use generate::{Gen, Int};
pub use rng::Rng;
pub use snapshot::{snapshot, snapshot_at};
pub use temp::TempDir;

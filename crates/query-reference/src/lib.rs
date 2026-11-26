//! A single-threaded query engine, kept unchanged as the reference that `tx0-query` is
//! tested against.
//!
//! The parallel engine must give the same values, emitted items and counts of computed and
//! reused queries as this one, for any history of inputs. This engine is small enough to be
//! checked by reading, so it is frozen: a fix here is a change of the specification and needs
//! the same care.
//!
//! A [`Db`] holds inputs, which are set from outside, and the memoized results of queries,
//! which are pure functions of inputs and other queries. A query reads only through its
//! [`Cx`], which records every input and query it reads. After inputs change, a stored
//! result is reused if none of the values it read changed since it was last verified.
//! Otherwise it is computed again, and if the new value has the same fingerprint as the old
//! one, queries that read it are not affected (early cutoff).
//!
//! The model is the red-green algorithm used by rustc and salsa:
//!
//! - Every change of an input starts a new [`Revision`].
//! - Every result records `verified_at`, the last revision in which it was known to be
//!   current, and `changed_at`, the revision in which its value last changed.
//! - A result is current if each dependency, brought up to date first, has
//!   `changed_at <= verified_at`. Dependencies are checked in the order they were read, so a
//!   query never evaluates a dependency that its new execution would not read. The results
//!   of one [`Cx::get_all`] call are brought up to date together before any of them is
//!   compared, since the call reads all of them whatever their values.
//!
//! Besides its value, a query may emit items such as diagnostics. They are fingerprinted
//! separately from the value, so a reader of the value is not affected when only the items
//! change, and the reverse.
//!
//! Every input has a [`Durability`]. A result remembers the lowest durability among the
//! inputs it depends on, and when no input of that durability or higher changed since it was
//! verified, it is reused without looking at its dependencies.
//!
//! This engine runs on one thread. Results do not depend on the order in which queries are
//! requested. A panic inside a query leaves the database unusable.

mod cx;
mod db;
mod table;

use std::fmt::Debug;
use std::hash::Hash;

use tx0_fingerprint::StableHash;

pub use cx::{Cx, Exhausted, Steps};
pub use db::{Db, Stats};

/// The step budget of a query that does not declare its own.
pub const DEFAULT_STEP_LIMIT: u64 = 1 << 24;

/// A key of an input or a query. Its stable hash identifies it across runs, for example in
/// cycle reports.
pub trait Key: Clone + Eq + Hash + Debug + StableHash + 'static {}

impl<T: Clone + Eq + Hash + Debug + StableHash + 'static> Key for T {}

/// A value of an input or a query, or an item emitted by a query.
pub trait Value: StableHash + 'static {}

impl<T: StableHash + 'static> Value for T {}

/// A value set from outside the database, such as the content of a file.
pub trait Input: 'static {
    const NAME: &'static str;
    type Key: Key;
    type Value: Value;
}

/// A pure function of inputs and other queries.
pub trait Query: 'static {
    const NAME: &'static str;
    /// How many steps one execution may charge before [`Steps::charge`] fails.
    const STEP_LIMIT: u64 = DEFAULT_STEP_LIMIT;
    type Key: Key;
    type Value: Value;
    /// Items the query may emit besides its value, `()` if none.
    type Emit: Value;

    /// Computes the value. It must read inputs and queries only through `cx`.
    fn compute(cx: &Cx<'_>, key: &Self::Key) -> Self::Value;
}

/// A point in the history of inputs. Starts at 1 and grows by one with each change.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Revision(u64);

impl Revision {
    const NEVER: Self = Self(0);
    const FIRST: Self = Self(1);

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// How rarely an input is expected to change. Results that depend only on durable inputs are
/// reused without verification while only less durable inputs change.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Durability {
    /// Source files that are being edited.
    Low,
    /// The structure of the workspace: the set of files and packages.
    Medium,
    /// Dependencies, the standard library and settings.
    High,
}

impl Durability {
    const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    const fn index(self) -> usize {
        self as usize
    }
}

//! Incremental computation with early cutoff, on many threads.
//!
//! An [`Engine`] owns a pool of worker threads and hands out [`Workspace`]s. A workspace holds
//! inputs, which are set from outside through an [`Edit`], and the memoized results of
//! queries, which are pure functions of inputs and other queries. A query reads only through
//! its [`Cx`], which records every input and query it reads. Requests run through a
//! [`Snapshot`] of one revision.
//!
//! # Incremental model
//!
//! The model is the red-green algorithm used by rustc and salsa:
//!
//! - Every edit that changes an input starts a new [`Revision`].
//! - Every result records `verified_at`, the last revision in which it was known to be
//!   current, and `changed_at`, the revision in which its value last changed.
//! - A result is current if each dependency, brought up to date first, has
//!   `changed_at <= verified_at`. Dependencies are checked in the order they were read, so a
//!   query never evaluates a dependency that its new execution would not read. The results of
//!   one [`Cx::get_all`] call are brought up to date together, in parallel, before any of them
//!   is compared, since the call reads all of them whatever their values.
//! - If a result has to be computed again and its fingerprint is unchanged, its `changed_at`
//!   stays, and queries that read it are not affected (early cutoff).
//!
//! Besides its value, a query may emit items such as diagnostics. They have their own
//! fingerprint, so a reader of the value is not affected when only the items change, and the
//! reverse. Every input has a [`Durability`]; a result whose dependencies are all durable is
//! reused without verification while only less durable inputs change.
//!
//! # Threads
//!
//! Parallelism comes from [`Cx::get_all`]: the caller and idle workers claim its keys one at a
//! time, and the results come back in the order of the keys. A thread that waits for a result
//! another thread is computing never picks up unrelated work, which could need a result held
//! further down its own stack. Before it blocks, it looks for a path of waiting threads back to
//! itself, so that a cycle of queries across threads is reported instead of hanging.
//!
//! An edit cancels the requests running on the revision it replaces. Their threads unwind at
//! the next read or step charge, every result they were computing returns to its previous
//! state, and [`Snapshot::run`] returns [`Cancelled`].
//!
//! Results never depend on the number of threads or on scheduling: recorded dependencies are
//! in read order with `get_all` groups in key order, step budgets are per execution, and
//! cancellation only decides whether something is computed, never what. The same edits give
//! the same values, emitted items and counts of computed and reused queries with one thread or
//! sixty-four.
//!
//! # Example
//!
//! ```
//! use tx0_query::{Cx, Durability, Engine, EngineConfig, Input, Priority, Query, Registry};
//!
//! struct Text;
//! impl Input for Text {
//!     const NAME: &'static str = "text";
//!     type Key = u32;
//!     type Value = String;
//! }
//!
//! struct Words;
//! impl Query for Words {
//!     const NAME: &'static str = "words";
//!     type Key = u32;
//!     type Value = usize;
//!     type Emit = ();
//!     fn compute(cx: &Cx<'_>, file: &u32) -> usize {
//!         cx.input::<Text>(file).map_or(0, |text| text.split_whitespace().count())
//!     }
//! }
//!
//! /// The words in all files, counted in parallel.
//! struct Total;
//! impl Query for Total {
//!     const NAME: &'static str = "total";
//!     type Key = Vec<u32>;
//!     type Value = usize;
//!     type Emit = ();
//!     fn compute(cx: &Cx<'_>, files: &Vec<u32>) -> usize {
//!         cx.get_all::<Words>(files).iter().map(|words| **words).sum()
//!     }
//! }
//!
//! let registry = Registry::new().input::<Text>().query::<Words>().query::<Total>();
//! let workspace = Engine::new(EngineConfig::with_threads(2), registry).workspace();
//!
//! let mut edit = workspace.edit();
//! edit.set::<Text>(1, "one two three".into(), Durability::Low);
//! edit.set::<Text>(2, "four five".into(), Durability::Low);
//! edit.commit();
//! let snapshot = workspace.snapshot(Priority::Interactive);
//! assert_eq!(*snapshot.run::<Total>(&vec![1, 2]).unwrap(), 5);
//!
//! let mut edit = workspace.edit();
//! edit.set::<Text>(2, "four  five".into(), Durability::Low);
//! edit.commit();
//! assert!(snapshot.run::<Total>(&vec![1, 2]).is_err(), "the edit cancelled the old snapshot");
//! let snapshot = workspace.snapshot(Priority::Interactive);
//! assert_eq!(*snapshot.run::<Total>(&vec![1, 2]).unwrap(), 5);
//! assert_eq!(workspace.stats().computed("total"), 1, "an equal count of words stops the update");
//! ```

mod cx;
mod engine;
mod pool;
mod registry;
mod run;
mod sync;
mod table;
mod wait;
mod workspace;

#[cfg(test)]
mod tests;

use std::fmt::Debug;
use std::hash::Hash;

use tx0_fingerprint::StableHash;

pub use cx::{Cx, Exhausted, Steps};
pub use engine::{Engine, EngineConfig};
pub use registry::Registry;
pub use workspace::{Cancelled, Edit, Snapshot, Stats, Workspace};

/// The step budget of a query that does not declare its own.
pub const DEFAULT_STEP_LIMIT: u64 = 1 << 24;

/// A key of an input or a query. Its stable hash identifies it across runs, for example in
/// cycle reports.
pub trait Key: Clone + Eq + Hash + Debug + StableHash + Send + Sync + 'static {}

impl<T: Clone + Eq + Hash + Debug + StableHash + Send + Sync + 'static> Key for T {}

/// A value of an input or a query, or an item emitted by a query.
pub trait Value: StableHash + Send + Sync + 'static {}

impl<T: StableHash + Send + Sync + 'static> Value for T {}

/// A value set from outside the engine, such as the content of a file.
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

    /// Computes the value. It must read inputs and queries only through `cx`, and must not
    /// depend on anything else: not on threads, time or the environment.
    fn compute(cx: &Cx<'_>, key: &Self::Key) -> Self::Value;
}

/// A point in the history of a workspace. Starts at 1 and grows by one with each edit that
/// changes an input.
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

/// Which requests idle workers serve first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Priority {
    /// Someone is waiting: the editor, a hook.
    Interactive,
    /// Results that follow from an interactive request, such as findings in dependents.
    Dependents,
    /// Everything else. With two or more workers, one of them never takes this work.
    Background,
}

impl Priority {
    const ALL: [Self; 3] = [Self::Interactive, Self::Dependents, Self::Background];

    const fn index(self) -> usize {
        self as usize
    }
}

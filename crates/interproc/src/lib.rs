//! The interprocedural scheduler.
//!
//! Analyses that use the summaries of callees are written as a [`Domain`]: a function from
//! one function's input (normally its [`Body`], or a record derived from it) and the
//! summaries of its callees to an output. The scheduler runs a domain
//! over a [`CallGraph`] bottom-up:
//!
//! - **Cold** ([`solve_cold`]): the strongly connected components of the call graph are
//!   solved callees first, in parallel. A component with one function and no call to
//!   itself is analysed once; a cycle is iterated in stable-key order from
//!   [`Domain::initial`], widened from iteration [`WIDEN_FROM`] and set to [`Domain::top`]
//!   if it has not settled after [`MAX_ITERATIONS`]. The result does not depend on the
//!   number of threads.
//! - **Warm** ([`update`]): after edits, the components of changed functions are solved
//!   again, and the wave continues to a caller only if a component fingerprint
//!   ([`Components`]) that the caller read changed. Every read of a callee summary is
//!   recorded as a [`Dep`] through [`CalleeSummaries`], so cutoff is exact: a caller is
//!   recomputed only when something it read is different. The result equals a cold solve
//!   of the edited program.
//!
//! The call graph is kept per file, as the other project indexes are: a file contributes
//! its functions with their call targets, and the [`ReverseIndex`] from callee to callers
//! is the union of the files' contributions, so replacing a file replaces exactly its
//! part.

mod graph;
mod hash;
mod reverse;
mod scc;
mod solve;

use tx0_fingerprint::Fingerprint;
use tx0_ir::{Body, FuncKey};
use tx0_summary::{Component, Summary};

pub use graph::{CallGraph, CallTargets, FuncNode, MAX_TARGETS, Targets};
pub use reverse::{FileContribution, ReverseIndex};
pub use scc::components;
pub use solve::{ColdStats, Dep, Entry, Store, Wave, solve_cold, update};

/// The iteration of a cycle from which outputs are widened.
pub const WIDEN_FROM: u32 = 3;
/// The iteration after which a cycle that has not settled is set to [`Domain::top`].
pub const MAX_ITERATIONS: u32 = 12;

/// An analysis over one body that reads the outputs of its callees.
///
/// `analyze` must be a function of the body, the targets of its call sites and the
/// components of callee outputs it reads through `callees`: two calls with equal inputs
/// return equal outputs. Callee outputs are read only through `callees`, which records each
/// read, and only for targets of the body's call sites.
pub trait Domain: Sync {
    /// What the domain reads of one function: its [`Body`], or a record derived from it
    /// that a front end caches per file.
    type Input: ?Sized;
    type Out: Clone + Send + Sync + PartialEq + Components;

    /// Analyses `body`.
    fn analyze(&self, body: &Self::Input, callees: &dyn CalleeSummaries<Self::Out>) -> Self::Out;

    /// The output assumed for members of a cycle before their first iteration, normally
    /// the bottom of the domain's order.
    fn initial(&self, func: &FuncKey) -> Self::Out;

    /// Combines the previous and the next output of a cycle member from iteration
    /// [`WIDEN_FROM`] on. Must reach a fixed point in finitely many steps.
    fn widen(&self, func: &FuncKey, previous: &Self::Out, next: Self::Out) -> Self::Out;

    /// The output of a function nothing is known of; used for cycles that do not settle.
    fn top(&self, func: &FuncKey) -> Self::Out;
}

/// Fingerprints of the parts of an output that callers depend on separately.
pub trait Components {
    /// Equal for outputs that callers reading `component` cannot tell apart.
    fn fingerprint(&self, component: Component) -> Fingerprint;
}

impl Components for Summary {
    fn fingerprint(&self, component: Component) -> Fingerprint {
        Summary::fingerprint(self, component)
    }
}

/// What a domain sees of the rest of the program while it analyses one body.
pub trait CalleeSummaries<S> {
    /// The targets of a call site of the body, by [`tx0_ir::Call::site`]. `None` for a site
    /// the call graph has no entry for, which is treated as unknown.
    fn targets(&self, site: u32) -> Option<&Targets>;

    /// The output of a callee, as far as `component` goes, and records that it was read.
    /// `None` when the callee is not part of the project (a library function): the read
    /// is recorded too, so the caller is recomputed if the callee appears.
    fn summary(&self, callee: &FuncKey, component: Component) -> Option<&S>;
}

/// Where the scheduler gets the inputs of a domain from, by default bodies. They are not
/// kept: a front end lowers them on demand, from a cache or from source.
pub trait Bodies<I: ?Sized = Body>: Sync {
    /// Calls `f` with the body of `func`. Returns `false` if there is none, in which case
    /// the function gets [`Domain::top`].
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&I)) -> bool;
}

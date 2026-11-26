//! The engine: workers shared by all workspaces.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::thread;

use crate::pool::{Pool, PoolShared};
use crate::registry::Registry;
use crate::wait::Waits;
use crate::workspace::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineConfig {
    /// Worker threads. Requests run on them, never on the thread that makes the request.
    pub threads: NonZeroUsize,
    /// Workers that may be started beyond `threads` while others are blocked inside a query,
    /// typically on a result that many queries need at once.
    pub spare_threads: usize,
    /// For tests: a seed that makes every synchronization point of the engine yield or sleep
    /// now and then. Results must not change.
    pub chaos: Option<u64>,
}

impl Default for EngineConfig {
    /// As many workers as the machine runs threads in parallel.
    fn default() -> Self {
        Self::with_threads(thread::available_parallelism().map_or(1, NonZeroUsize::get))
    }
}

impl EngineConfig {
    /// `threads` workers and twice as many spares.
    ///
    /// # Panics
    ///
    /// If `threads` is zero.
    #[must_use]
    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads: NonZeroUsize::new(threads).expect("at least one thread"),
            spare_threads: 2 * threads,
            chaos: None,
        }
    }
}

/// Worker threads and the queries they can run, shared by all workspaces made from it.
/// Dropping the last handle stops the workers.
#[derive(Debug)]
pub struct Engine {
    shared: Arc<Shared>,
    pool: Pool,
}

/// The part of the engine that running work refers to. It does not own the workers, so that
/// work finishing on a worker never has to join that worker.
#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) registry: Registry,
    pub(crate) pool: Arc<PoolShared>,
    pub(crate) waits: Waits,
    pub(crate) chaos: Option<u64>,
}

impl Engine {
    #[must_use]
    pub fn new(config: EngineConfig, registry: Registry) -> Arc<Self> {
        let pool = Pool::new(config.threads.get(), config.spare_threads, config.chaos);
        let shared = Arc::new(Shared {
            registry,
            pool: Arc::clone(pool.shared()),
            waits: Waits::default(),
            chaos: config.chaos,
        });
        Arc::new(Self { shared, pool })
    }

    /// A new workspace with no inputs.
    #[must_use]
    pub fn workspace(self: &Arc<Self>) -> Arc<Workspace> {
        Arc::new(Workspace::new(Arc::clone(self), Arc::clone(&self.shared)))
    }

    #[must_use]
    pub fn threads(&self) -> usize {
        self.pool.shared().threads()
    }
}
